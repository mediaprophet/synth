#!/usr/bin/env python3
"""TW-19 / TR-04: eleven sculpted Australian parrot and cockatoo repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. The generator
script stays here. Produce/preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit.

Modelled on dacelo-novaeguineae. Bodies are 16..20-point tangent-framed cubic
lofts (hypermedia.manifold.loft, samples 3, caps, 20% joint collars), not
4-vertex slabs or cylinder cans. dist/<slug>.10d is the multi-material
assembly container. dist/<slug>-pbr.10d keeps the sealed SKL2 / EONT / HOLO /
UV01 / MAT4 chain. Previews are rendered from the assembly container.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import shutil
import struct
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import hmc_v2_scaffold as scaffold  # noqa: E402
from organic_loft_kit import loft_sections  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-19"
TRAITS = HERE / "trait-cache"

CLIPS = [
    "PerchIdleLook",
    "GroundForageHop",
    "CrestRaiseCall",
    "TakeoffWingbeat",
    "SoarGlideTurn",
    "BranchAlightFoldWings",
    "PreenFeathers",
]
TRIGGERS = [
    "trigger_eucalypt_branch_perch",
    "trigger_flock_call_chorus",
    "trigger_seed_or_blossom_forage",
    "trigger_takeoff_on_approach",
    "trigger_inspect_specimen",
]
MORPHS = [
    "ThroatSyrinxCallInflate",
    "CrestRaiseSpread",
    "PlumageFluffRuffle",
]


def n(value: float) -> str:
    text = f"{float(value):.6f}"
    if text == "-0.000000":
        return "0.000000"
    return text


def _span(a, b, minimum):
    lo, hi = (a, b) if a <= b else (b, a)
    if hi - lo < minimum:
        hi = lo + minimum
    return lo, hi


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.52, metal=0.0):
    x0, x1 = _span(xa, xb, 0.0008)
    y0, y1 = _span(ya, yb, 0.0006)
    z0, z1 = _span(za, zb, 0.0008)
    parts.append((key, parent, "box", (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.5, metal=0.0):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    if math.sqrt(dx * dx + dy * dy + dz * dz) < 0.0012:
        bz = az + 0.0012
    rad = max(0.0008, float(radius))
    parts.append((key, parent, "tube", (ax, ay, az, bx, by, bz, rad, rad * 0.72), rgb, rough, metal, semantic))


def add_beam(parts, key, parent, a, b, half_u, half_s, rgb, semantic, rough=0.55, metal=0.0):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    if math.sqrt(dx * dx + dy * dy + dz * dz) < 0.0012:
        bz = az + 0.0012
    parts.append(
        (
            key,
            parent,
            "beam",
            (ax, ay, az, bx, by, bz, max(0.0005, half_u), max(0.0008, half_s)),
            rgb,
            rough,
            metal,
            semantic,
        )
    )


def add_sphere(parts, key, parent, center, radius, rgb, semantic, rough=0.48, metal=0.0):
    cx, cy, cz = center
    parts.append((key, parent, "sphere", (cx, cy, cz, max(0.001, float(radius))), rgb, rough, metal, semantic))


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
        taper = 1.0 - 0.22 * t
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


def _beam_rings(geom) -> list:
    x0, y0, z0, x1, y1, z1, hu, hs, sx, sy, sz, bx, by, bz = _tube_frame(geom)
    rings = []
    for i in range(3):
        t = i / 2.0
        cx = x0 + (x1 - x0) * t
        cy = y0 + (y1 - y0) * t
        cz = z0 + (z1 - z0) * t
        widen = 0.55 + 0.45 * t
        ring = []
        for su, sb in ((-widen, -1.0), (widen, -1.0), (widen, 1.0), (-widen, 1.0)):
            ring.append(
                [
                    cx + su * hs * sx + sb * hu * bx,
                    cy + su * hs * sy + sb * hu * by,
                    cz + su * hs * sz + sb * hu * bz,
                ]
            )
        rings.append(ring)
    return rings


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind == "organic":
        return geom
    if kind == "sphere":
        raise RuntimeError("spheres are not lofted")
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        rings = []
        for i in range(3):
            y = y0 + (y1 - y0) * (i / 2.0)
            rings.append([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]])
        return rings
    if kind == "tube":
        return _tube_rings(geom)
    return _beam_rings(geom)


def part_bounds(part):
    kind = part[2]
    geom = part[3]
    if kind == "organic":
        xs = [p[0] for ring in geom for p in ring]
        ys = [p[1] for ring in geom for p in ring]
        zs = [p[2] for ring in geom for p in ring]
        return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))
    if kind == "sphere":
        cx, cy, cz, radius = geom
        return (cx - radius, cx + radius, cy - radius, cy + radius, cz - radius, cz + radius)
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


def model_aabb(model):
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.0002), 5) for v in maxs]


def centroid(part):
    kind = part[2]
    geom = part[3]
    if kind == "organic":
        pts = [p for ring in geom for p in ring]
        count = float(len(pts))
        return (
            sum(p[0] for p in pts) / count,
            sum(p[1] for p in pts) / count,
            sum(p[2] for p in pts) / count,
        )
    if kind == "sphere":
        return (geom[0], geom[1], geom[2])
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)
    x0, y0, z0, x1, y1, z1, _hu, _hs = geom
    return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)


def bone_len(part):
    if part[2] == "sphere":
        return max(0.001, part[3][3] * 2.0)
    bounds = part_bounds(part)
    dx = bounds[1] - bounds[0]
    dy = bounds[3] - bounds[2]
    dz = bounds[5] - bounds[4]
    return max(0.001, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def lift_to_ground(parts: list) -> list:
    low = min(part_bounds(part)[2] for part in parts)
    if abs(low) < 1e-8:
        return parts
    shift = -low
    lifted = []
    for key, parent, kind, geom, rgb, rough, metal, semantic in parts:
        if kind == "organic":
            geom = [[[p[0], round(p[1] + shift, 5), p[2]] for p in ring] for ring in geom]
        elif kind == "box":
            x0, x1, y0, y1, z0, z1 = geom
            geom = (x0, x1, y0 + shift, y1 + shift, z0, z1)
        elif kind == "sphere":
            cx, cy, cz, radius = geom
            geom = (cx, cy + shift, cz, radius)
        else:
            x0, y0, z0, x1, y1, z1, hu, hs = geom
            geom = (x0, y0 + shift, z0, x1, y1 + shift, z1, hu, hs)
        lifted.append((key, parent, kind, geom, rgb, rough, metal, semantic))
    return lifted


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def dims_of(trait: dict) -> tuple[float, float, float]:
    dims = trait["dimensions_si"]
    body = float(dims.get("adult_body_length_m") or dims["primary_extent_m"])
    span = float(dims.get("wingspan_m") or body * 1.6)
    mass = float(dims["adult_mass_kg"])
    return body, span, mass


def station(x, y, z, rx, ry):
    return ((float(x), float(y), float(z)), max(0.00045, float(rx)), max(0.00045, float(ry)))


def add_organic(parts, key, parent, spine, rgb, semantic, rough=0.56, metal=0.0, k=20, kind="ellipse", **ring_kw):
    sections = loft_sections(spine, k=k, kind=kind, frame="lateral", collar_frac=0.20, **ring_kw)
    parts.append((key, parent, "organic", sections, tuple(rgb), rough, metal, semantic))


def crest_bundle(style: str, length: float):
    """Three overlapping crest lofts. The root ring is buried in the crown."""
    y = 0.548 * length
    z = 0.300 * length
    if style == "wispy":
        spines = [
            [
                station(0, y - 0.012 * length, z - 0.012 * length, 0.008 * length, 0.012 * length),
                station(0, y + 0.028 * length, z + 0.035 * length, 0.006 * length, 0.010 * length),
                station(0, y + 0.042 * length, z + 0.075 * length, 0.004 * length, 0.008 * length),
            ],
            [
                station(0, y + 0.042 * length, z + 0.075 * length, 0.005 * length, 0.008 * length),
                station(0, y + 0.030 * length, z + 0.115 * length, 0.004 * length, 0.006 * length),
                station(0, y + 0.008 * length, z + 0.150 * length, 0.003 * length, 0.005 * length),
            ],
            [
                station(0, y + 0.008 * length, z + 0.150 * length, 0.003 * length, 0.0045 * length),
                station(0, y - 0.012 * length, z + 0.175 * length, 0.0022 * length, 0.0032 * length),
                station(0, y - 0.032 * length, z + 0.190 * length, 0.0016 * length, 0.0022 * length),
            ],
        ]
        return spines, "scallop", {"lobes": 7, "amplitude": 0.46}
    if style == "fan_forward":
        spines = [
            [
                station(0, y - 0.012 * length, z, 0.012 * length, 0.032 * length),
                station(0, y + 0.070 * length, z + 0.012 * length, 0.014 * length, 0.050 * length),
                station(0, y + 0.120 * length, z + 0.030 * length, 0.012 * length, 0.060 * length),
            ],
            [
                station(0, y + 0.120 * length, z + 0.030 * length, 0.012 * length, 0.054 * length),
                station(0, y + 0.180 * length, z + 0.060 * length, 0.010 * length, 0.064 * length),
                station(0, y + 0.220 * length, z + 0.090 * length, 0.008 * length, 0.048 * length),
            ],
            [
                station(0, y + 0.220 * length, z + 0.090 * length, 0.008 * length, 0.040 * length),
                station(0, y + 0.240 * length, z + 0.130 * length, 0.006 * length, 0.028 * length),
                station(0, y + 0.205 * length, z + 0.165 * length, 0.004 * length, 0.016 * length),
            ],
        ]
        return spines, "scallop", {"lobes": 8, "amplitude": 0.16}
    if style == "banded":
        spines = [
            [
                station(0, y - 0.008 * length, z - 0.008 * length, 0.012 * length, 0.028 * length),
                station(0, y + 0.075 * length, z + 0.008 * length, 0.012 * length, 0.046 * length),
                station(0, y + 0.130 * length, z + 0.024 * length, 0.010 * length, 0.052 * length),
            ],
            [
                station(0, y + 0.130 * length, z + 0.024 * length, 0.010 * length, 0.048 * length),
                station(0, y + 0.190 * length, z + 0.045 * length, 0.009 * length, 0.056 * length),
                station(0, y + 0.230 * length, z + 0.075 * length, 0.007 * length, 0.042 * length),
            ],
            [
                station(0, y + 0.230 * length, z + 0.075 * length, 0.007 * length, 0.034 * length),
                station(0, y + 0.250 * length, z + 0.115 * length, 0.005 * length, 0.024 * length),
                station(0, y + 0.225 * length, z + 0.155 * length, 0.004 * length, 0.014 * length),
            ],
        ]
        return spines, "scallop", {"lobes": 6, "amplitude": 0.14}
    if style == "helmet":
        spines = [
            [
                station(0, y - 0.020 * length, z - 0.020 * length, 0.022 * length, 0.042 * length),
                station(0, y + 0.035 * length, z - 0.006 * length, 0.024 * length, 0.058 * length),
                station(0, y + 0.060 * length, z + 0.015 * length, 0.016 * length, 0.048 * length),
            ],
            [
                station(0, y + 0.060 * length, z + 0.015 * length, 0.014 * length, 0.042 * length),
                station(0, y + 0.082 * length, z + 0.035 * length, 0.012 * length, 0.036 * length),
                station(0, y + 0.092 * length, z + 0.055 * length, 0.008 * length, 0.024 * length),
            ],
            [
                station(0, y + 0.092 * length, z + 0.055 * length, 0.007 * length, 0.020 * length),
                station(0, y + 0.098 * length, z + 0.075 * length, 0.005 * length, 0.014 * length),
                station(0, y + 0.086 * length, z + 0.095 * length, 0.003 * length, 0.008 * length),
            ],
        ]
        return spines, "ellipse", {}
    if style == "short":
        spines = [
            [
                station(0, y - 0.016 * length, z, 0.016 * length, 0.030 * length),
                station(0, y + 0.022 * length, z + 0.016 * length, 0.014 * length, 0.034 * length),
                station(0, y + 0.042 * length, z + 0.032 * length, 0.010 * length, 0.022 * length),
            ],
            [
                station(0, y + 0.042 * length, z + 0.032 * length, 0.009 * length, 0.018 * length),
                station(0, y + 0.058 * length, z + 0.048 * length, 0.007 * length, 0.014 * length),
                station(0, y + 0.066 * length, z + 0.058 * length, 0.005 * length, 0.010 * length),
            ],
            [
                station(0, y + 0.066 * length, z + 0.058 * length, 0.004 * length, 0.008 * length),
                station(0, y + 0.072 * length, z + 0.070 * length, 0.003 * length, 0.006 * length),
                station(0, y + 0.062 * length, z + 0.080 * length, 0.002 * length, 0.004 * length),
            ],
        ]
        return spines, "ellipse", {}
    spines = [
        [
            station(0, y - 0.020 * length, z, 0.014 * length, 0.024 * length),
            station(0, y + 0.008 * length, z + 0.012 * length, 0.012 * length, 0.022 * length),
            station(0, y + 0.022 * length, z + 0.022 * length, 0.008 * length, 0.016 * length),
        ],
        [
            station(0, y + 0.022 * length, z + 0.022 * length, 0.007 * length, 0.014 * length),
            station(0, y + 0.032 * length, z + 0.032 * length, 0.005 * length, 0.010 * length),
            station(0, y + 0.036 * length, z + 0.040 * length, 0.004 * length, 0.007 * length),
        ],
        [
            station(0, y + 0.036 * length, z + 0.040 * length, 0.003 * length, 0.006 * length),
            station(0, y + 0.040 * length, z + 0.048 * length, 0.0024 * length, 0.004 * length),
            station(0, y + 0.032 * length, z + 0.054 * length, 0.0018 * length, 0.003 * length),
        ],
    ]
    return spines, "ellipse", {}


def crest_points(style: str, root, length: float):
    """Retained for callers. Crest geometry is authored by crest_bundle."""
    x, y, z = root
    if style == "fan_forward":
        return [
            (x, y, z),
            (x, y + 0.09 * length, z + 0.012 * length),
            (x, y + 0.16 * length, z + 0.04 * length),
            (x, y + 0.11 * length, z + 0.09 * length),
        ]
    if style == "banded":
        return [
            (x, y, z),
            (x, y + 0.08 * length, z + 0.008 * length),
            (x, y + 0.15 * length, z + 0.03 * length),
            (x, y + 0.10 * length, z + 0.08 * length),
        ]
    if style == "wispy":
        # Gang-gang: a short forehead curl, not an antenna above the skull.
        return [
            (x, y, z),
            (x, y + 0.016 * length, z + 0.018 * length),
            (x, y + 0.026 * length, z + 0.040 * length),
            (x, y + 0.010 * length, z + 0.062 * length),
        ]
    if style == "short":
        return [
            (x, y, z),
            (x, y + 0.028 * length, z + 0.008 * length),
            (x, y + 0.048 * length, z + 0.016 * length),
            (x, y + 0.062 * length, z + 0.028 * length),
        ]
    return [
        (x, y, z),
        (x, y + 0.012 * length, z + 0.010 * length),
        (x, y + 0.020 * length, z + 0.018 * length),
        (x, y + 0.024 * length, z + 0.026 * length),
    ]


def build_parrot(length: float, span: float, spec: dict) -> list:
    """Teardrop cubic torso, hooked bill, crested crown, layered wing vanes, fanned rectrices, zygodactyl talons."""
    parts = []
    col = spec["colors"]
    length = float(length)
    span = float(span)
    secondary = tuple(col["wing"][i] * 0.55 + col["primary"][i] * 0.45 for i in range(3))

    def add(key, parent, spine, rgb, semantic, rough=0.56, metal=0.0, k=24, kind="ellipse", **kw):
        add_organic(parts, key, parent, spine, rgb, semantic, rough, metal, k, kind, **kw)

    add(
        "synsacrum", None,
        [
            station(0, 0.250 * length, -0.24 * length, 0.042 * length, 0.038 * length),
            station(0, 0.262 * length, -0.14 * length, 0.078 * length, 0.070 * length),
            station(0, 0.270 * length, -0.02 * length, 0.098 * length, 0.088 * length),
            station(0, 0.278 * length, 0.08 * length, 0.090 * length, 0.082 * length),
            station(0, 0.288 * length, 0.16 * length, 0.064 * length, 0.056 * length),
            station(0, 0.302 * length, 0.21 * length, 0.046 * length, 0.042 * length),
        ],
        col["body"], "synsacrum", rough=0.62,
    )
    add(
        "breast", "synsacrum",
        [
            station(0, 0.208 * length, -0.02 * length, 0.062 * length, 0.058 * length),
            station(0, 0.216 * length, 0.08 * length, 0.074 * length, 0.066 * length),
            station(0, 0.230 * length, 0.15 * length, 0.058 * length, 0.052 * length),
            station(0, 0.256 * length, 0.20 * length, 0.040 * length, 0.036 * length),
        ],
        col["breast"], "breast", rough=0.60,
    )
    add(
        "mantle", "synsacrum",
        [
            station(0, 0.328 * length, -0.12 * length, 0.040 * length, 0.048 * length),
            station(0, 0.346 * length, -0.01 * length, 0.046 * length, 0.056 * length),
            station(0, 0.350 * length, 0.08 * length, 0.038 * length, 0.046 * length),
            station(0, 0.338 * length, 0.15 * length, 0.028 * length, 0.034 * length),
        ],
        col["mantle"], "mantle", rough=0.58,
    )
    add(
        "neck", "synsacrum",
        [
            station(0, 0.300 * length, 0.190 * length, 0.046 * length, 0.042 * length),
            station(0, 0.350 * length, 0.220 * length, 0.036 * length, 0.034 * length),
            station(0, 0.400 * length, 0.240 * length, 0.030 * length, 0.028 * length),
            station(0, 0.450 * length, 0.255 * length, 0.028 * length, 0.026 * length),
            station(0, 0.485 * length, 0.270 * length, 0.032 * length, 0.030 * length),
        ],
        col["neck"], "neck", rough=0.58,
    )
    add(
        "cranium", "neck",
        [
            station(0, 0.470 * length, 0.250 * length, 0.034 * length, 0.032 * length),
            station(0, 0.505 * length, 0.285 * length, 0.056 * length, 0.052 * length),
            station(0, 0.512 * length, 0.330 * length, 0.050 * length, 0.048 * length),
            station(0, 0.490 * length, 0.372 * length, 0.034 * length, 0.032 * length),
            station(0, 0.468 * length, 0.392 * length, 0.022 * length, 0.020 * length),
        ],
        col["cranium"], "cranium", rough=0.48,
    )
    add(
        "face_mark", "cranium",
        [
            station(0, 0.488 * length, 0.348 * length, 0.016 * length, 0.050 * length),
            station(0, 0.478 * length, 0.380 * length, 0.018 * length, 0.046 * length),
            station(0, 0.466 * length, 0.402 * length, 0.012 * length, 0.028 * length),
        ],
        col["face"], "face_mark", rough=0.50, kind="scallop", lobes=2, amplitude=0.28,
    )
    spines, crest_kind, crest_kw = crest_bundle(spec["crest"], length)
    parent = "cranium"
    for name, spine, rgb in zip(
        ("crest_base", "crest_mid", "crest_tip"),
        spines,
        (col["crest_base"], col["crest_mid"], col["crest_tip"]),
    ):
        add(name, parent, spine, rgb, name, rough=0.58, k=24, kind=crest_kind, **crest_kw)
        parent = name
    bill = spec["bill"] * length
    bill_r = spec["bill_r"] * length
    by = 0.468 * length
    bz = 0.385 * length
    cere_rgb = (0.20, 0.45, 0.78) if spec["slug"] == "melopsittacus-undulatus" else (0.78, 0.46, 0.20)
    add(
        "cere", "cranium",
        [
            station(0, by + bill_r * 0.25, bz - 0.012 * length, bill_r * 0.72, bill_r * 0.62),
            station(0, by + bill_r * 0.05, bz + 0.06 * bill, bill_r * 0.95, bill_r * 0.78),
            station(0, by - 0.04 * bill, bz + 0.16 * bill, bill_r * 0.62, bill_r * 0.50),
        ],
        cere_rgb, "cere", rough=0.42, k=22,
    )
    add(
        "maxilla", "cranium",
        [
            station(0, by, bz, bill_r, bill_r * 0.82),
            station(0, by - 0.08 * bill, bz + 0.42 * bill, bill_r * 0.70, bill_r * 0.58),
            station(0, by - 0.20 * bill, bz + 0.72 * bill, bill_r * 0.46, bill_r * 0.38),
        ],
        col["bill"], "maxilla", rough=0.34, k=24,
    )
    add(
        "maxilla_hook", "maxilla",
        [
            station(0, by - 0.20 * bill, bz + 0.72 * bill, bill_r * 0.42, bill_r * 0.34),
            station(0, by - 0.48 * bill, bz + 0.88 * bill, bill_r * 0.26, bill_r * 0.20),
            station(0, by - 0.88 * bill, bz + 0.78 * bill, bill_r * 0.12, bill_r * 0.10),
            station(0, by - 1.05 * bill, bz + 0.66 * bill, bill_r * 0.06, bill_r * 0.05),
        ],
        col["bill"], "maxilla_hook", rough=0.32, k=22,
    )
    add(
        "mandible", "cranium",
        [
            station(0, by - bill_r * 0.95, bz + 0.01 * length, bill_r * 0.55, bill_r * 0.46),
            station(0, by - bill_r * 1.05 - 0.10 * bill, bz + 0.38 * bill, bill_r * 0.38, bill_r * 0.30),
            station(0, by - bill_r * 1.15 - 0.22 * bill, bz + 0.58 * bill, bill_r * 0.18, bill_r * 0.14),
        ],
        col["mandible"], "mandible", rough=0.36, k=22,
    )
    for side, sign in (("l", -1.0), ("r", 1.0)):
        add(
            f"eye_{side}", "cranium",
            [
                station(sign * 0.038 * length, 0.508 * length, 0.345 * length, 0.012 * length, 0.010 * length),
                station(sign * 0.056 * length, 0.510 * length, 0.356 * length, 0.015 * length, 0.013 * length),
                station(sign * 0.066 * length, 0.508 * length, 0.364 * length, 0.008 * length, 0.007 * length),
            ],
            col["eye"], f"eye_{side}", rough=0.16, metal=0.04, k=22,
        )
    vane = max(0.036 * length, min(0.068 * length, span * 0.036))
    for side, sign in (("l", -1.0), ("r", 1.0)):
        bone = sign * 0.052 * length
        flank = sign * 0.074 * length
        thick = 0.0045 * length
        add(
            f"humerus_{side}", "mantle",
            [
                station(bone, 0.312 * length, 0.08 * length, 0.016 * length, 0.014 * length),
                station(bone, 0.302 * length, -0.01 * length, 0.014 * length, 0.012 * length),
                station(bone, 0.294 * length, -0.10 * length, 0.012 * length, 0.010 * length),
            ],
            col["wing"], f"humerus_{side}", rough=0.60, k=24,
        )
        add(
            f"coverts_{side}", f"humerus_{side}",
            [
                station(flank, 0.330 * length, 0.06 * length, vane * 0.42, thick),
                station(flank, 0.318 * length, -0.02 * length, vane * 0.72, thick * 0.85),
                station(flank, 0.306 * length, -0.10 * length, vane * 0.36, thick * 0.7),
            ],
            col["wing"], f"coverts_{side}", rough=0.58, k=22, kind="scallop", lobes=6, amplitude=0.10,
        )
        add(
            f"ulna_{side}", f"humerus_{side}",
            [
                station(bone, 0.294 * length, -0.10 * length, 0.012 * length, 0.010 * length),
                station(bone * 0.92, 0.286 * length, -0.18 * length, 0.010 * length, 0.009 * length),
                station(flank * 0.85, 0.278 * length, -0.24 * length, 0.008 * length, 0.007 * length),
            ],
            col["wing"], f"ulna_{side}", rough=0.60, k=24,
        )
        add(
            f"secondaries_{side}", f"ulna_{side}",
            [
                station(flank, 0.300 * length, -0.06 * length, vane * 0.48, thick),
                station(flank, 0.286 * length, -0.16 * length, vane * 0.82, thick * 0.8),
                station(flank, 0.274 * length, -0.26 * length, vane * 0.40, thick * 0.65),
            ],
            secondary, f"secondaries_{side}", rough=0.58, k=22, kind="scallop", lobes=8, amplitude=0.12,
        )
        tip_z = -0.20 * length
        add(
            f"primaries_{side}", f"ulna_{side}",
            [
                station(flank, 0.286 * length, -0.18 * length, vane * 0.46, thick),
                station(flank * 0.92, 0.272 * length, ( -0.18 * length + tip_z) * 0.5, vane, thick * 0.75),
                station(flank * 0.80, 0.258 * length, tip_z, vane * 0.32, thick * 0.55),
            ],
            col["primary"], f"primaries_{side}", rough=0.58, k=24, kind="scallop", lobes=8, amplitude=0.14,
        )
    tail_len = spec["tail"] * length
    z0 = -0.20 * length
    y0 = 0.255 * length
    add(
        "tail_base", "synsacrum",
        [
            station(0, y0, z0 + 0.05 * length, 0.028 * length, 0.024 * length),
            station(0, y0 + 0.004 * length, z0, 0.020 * length, 0.018 * length),
            station(0, y0, z0 - 0.04 * length, 0.012 * length, 0.014 * length),
        ],
        col["tail"], "tail_base", rough=0.58, k=24,
    )
    add(
        "tail_fan", "tail_base",
        [
            station(0, y0 + 0.01 * length, z0 - 0.02 * length, 0.016 * length, 0.014 * length),
            station(0, y0 + 0.012 * length, z0 - 0.38 * tail_len, 0.022 * length, 0.020 * length),
            station(0, y0 + 0.006 * length, z0 - 0.72 * tail_len, 0.018 * length, 0.016 * length),
            station(0, y0 - 0.004 * length, z0 - tail_len, 0.008 * length, 0.008 * length),
        ],
        col["tail"], "tail_fan", rough=0.58, k=24, kind="scallop", lobes=6, amplitude=0.12,
    )
    for name, sign in (("tail_left", -1.0), ("tail_right", 1.0)):
        add(
            name, "tail_base",
            [
                station(sign * 0.016 * length, y0 + 0.016 * length, z0 - 0.02 * length, 0.012 * length, 0.010 * length),
                station(sign * 0.030 * length, y0 + 0.014 * length, z0 - 0.36 * tail_len, 0.016 * length, 0.012 * length),
                station(sign * 0.040 * length, y0 + 0.006 * length, z0 - 0.68 * tail_len, 0.012 * length, 0.009 * length),
                station(sign * 0.046 * length, y0 - 0.004 * length, z0 - 0.88 * tail_len, 0.006 * length, 0.005 * length),
            ],
            col["tail"], name, rough=0.58, k=22, kind="scallop", lobes=5, amplitude=0.10,
        )
    for side, sign in (("l", -1.0), ("r", 1.0)):
        hip = (sign * 0.042 * length, 0.220 * length, 0.02 * length)
        knee = (sign * 0.048 * length, 0.120 * length, 0.006 * length)
        ankle = (sign * 0.050 * length, 0.048 * length + 0.006, 0.016 * length)
        foot = (sign * 0.052 * length, 0.020 * length + 0.008, 0.022 * length)
        add(
            f"thigh_{side}", "synsacrum",
            [
                station(*hip, 0.032 * length, 0.028 * length),
                station(*knee, 0.020 * length, 0.018 * length),
                station(*ankle, 0.012 * length, 0.011 * length),
            ],
            col["body"], f"thigh_{side}", rough=0.64, k=24,
        )
        add(
            f"tarsus_{side}", f"thigh_{side}",
            [
                station(*ankle, 0.010 * length, 0.009 * length),
                station(sign * 0.051 * length, 0.030 * length + 0.006, 0.018 * length, 0.008 * length, 0.007 * length),
                station(*foot, 0.006 * length, 0.0055 * length),
            ],
            col["leg"], f"tarsus_{side}", rough=0.58, k=22,
        )
        toes = (
            ("toes_fore", 0.22 * sign, 0.058 * length, 0.0),
            ("toes_fore_inner", 0.05 * sign, 0.050 * length, 0.004 * length),
            ("toes_rear", math.pi - 0.28 * sign, 0.042 * length, 0.0),
            ("toes_rear_inner", math.pi - 0.08 * sign, 0.036 * length, 0.003 * length),
        )
        for toe_name, yaw, toe_len, y_bias in toes:
            key = f"{toe_name}_{side}" if toe_name in ("toes_fore", "toes_rear") else f"{toe_name}_{side}"
            spine = []
            for t, rad in ((0.0, 0.0072), (0.48, 0.0050), (1.0, 0.0020)):
                spine.append(station(
                    foot[0] + math.sin(yaw) * toe_len * t,
                    foot[1] * (1.0 - t) + (0.004 + y_bias) * t + 0.005 * math.sin(math.pi * t),
                    foot[2] + math.cos(yaw) * toe_len * t,
                    rad * length,
                    rad * length * 0.72,
                ))
            add(key, f"tarsus_{side}", spine, col["leg"], key, rough=0.50, k=22)
    return parts


def validate_parts(slug: str, parts: list) -> None:
    keys = [part[0] for part in parts]
    if len(keys) < 26 or len(keys) > 48:
        raise RuntimeError(f"{slug} joint count {len(keys)} is outside 26-48")
    if len(set(keys)) != len(keys):
        raise RuntimeError(f"{slug} duplicate part keys")
    seen = set()
    for key, parent, _kind, _geom, _rgb, _rough, _metal, _sem in parts:
        if parent is not None and parent not in seen:
            raise RuntimeError(f"{slug} parent {parent} of {key} is missing or forward")
        seen.add(key)
    required = {
        "cranium", "crest_base", "crest_mid", "crest_tip", "maxilla", "maxilla_hook", "mandible",
        "humerus_l", "ulna_l", "primaries_l", "humerus_r", "ulna_r", "primaries_r",
        "tail_fan", "toes_fore_l", "toes_rear_l", "toes_fore_r", "toes_rear_r",
    }
    missing = required - set(keys)
    if missing:
        raise RuntimeError(f"{slug} missing {sorted(missing)}")


def swing_for(key: str) -> float:
    if any(token in key for token in ("crest", "humerus", "ulna", "primar", "toe", "mandible", "maxilla", "tail")):
        return 0.9
    if any(token in key for token in ("neck", "tarsus", "thigh")):
        return 0.62
    return 0.3


def sem_id(key: str) -> str:
    if key.startswith("eye"):
        return "UBERON:0000970"
    if key == "cere" or "maxilla" in key or "mandible" in key:
        return "UBERON:0000975"
    if key.startswith("crest") or key.startswith("tail") or key.startswith("primar"):
        return "UBERON:0000019"
    if key.startswith("humerus") or key.startswith("ulna"):
        return "UBERON:0000976"
    if key.startswith("toe") or key.startswith("tarsus") or key.startswith("thigh"):
        return "UBERON:0002103"
    if key == "cranium":
        return "UBERON:0000168"
    if key == "neck":
        return "UBERON:0001049"
    return "UBERON:0000026"


# Coarse public biogeographic centroids. Not street addresses and not residential sites.
CATALOG = [
    {
        "slug": "callocephalon-fimbriatum",
        "title": "Callocephalon fimbriatum (Gang-gang Cockatoo)",
        "crest": "wispy", "tail": 0.26, "bill": 0.075, "bill_r": 0.022,
        "hz": (420.0, 780.0), "lat": -35.65, "lon": 148.95, "elev": 980.0,
        "dimorphic": True, "primary_sex": "male",
        "tint": (0.42, 0.40, 0.40),
        "colors": {
            "body": (0.38, 0.39, 0.41), "breast": (0.40, 0.41, 0.43), "mantle": (0.30, 0.31, 0.33),
            "neck": (0.62, 0.16, 0.14), "cranium": (0.78, 0.12, 0.10), "face": (0.72, 0.14, 0.12),
            "crest_base": (0.75, 0.13, 0.11), "crest_mid": (0.82, 0.16, 0.12), "crest_tip": (0.70, 0.10, 0.09),
            "bill": (0.76, 0.50, 0.22), "mandible": (0.68, 0.44, 0.20), "wing": (0.33, 0.34, 0.36),
            "primary": (0.10, 0.11, 0.12), "tail": (0.16, 0.17, 0.18), "leg": (0.58, 0.36, 0.16),
            "eye": (0.05, 0.04, 0.04),
        },
        "male_note": "Slate-grey body with a scarlet head and a wispy forward crest.",
        "female_note": "Grey head and crest, with yellow-orange barring across the breast and belly.",
        "blurb": "Stocky slate cockatoo. The modelled male has a scarlet head and a short filamentous crest curled forward. The bill is a deep hook. Folded wings lie along the flank and the zygodactyl toes meet the ground.",
    },
    {
        "slug": "platycercus-elegans",
        "title": "Platycercus elegans (Crimson Rosella)",
        "crest": "cap", "tail": 0.36, "bill": 0.07, "bill_r": 0.016,
        "hz": (2400.0, 3200.0), "lat": -37.55, "lon": 145.35, "elev": 420.0,
        "dimorphic": False, "primary_sex": "adult",
        "tint": (0.62, 0.10, 0.14),
        "colors": {
            "body": (0.72, 0.08, 0.12), "breast": (0.78, 0.10, 0.14), "mantle": (0.55, 0.08, 0.12),
            "neck": (0.70, 0.09, 0.13), "cranium": (0.16, 0.28, 0.72), "face": (0.12, 0.22, 0.62),
            "crest_base": (0.74, 0.09, 0.12), "crest_mid": (0.68, 0.08, 0.11), "crest_tip": (0.60, 0.07, 0.10),
            "bill": (0.82, 0.78, 0.62), "mandible": (0.75, 0.70, 0.55), "wing": (0.14, 0.24, 0.62),
            "primary": (0.08, 0.14, 0.40), "tail": (0.12, 0.26, 0.70), "leg": (0.42, 0.36, 0.28),
            "eye": (0.06, 0.05, 0.04),
        },
        "male_note": "Crimson body, blue cheeks, blue flight feathers, and a long blue tail.",
        "female_note": "Same crimson and blue pattern; females are only slightly duller.",
        "blurb": "Crimson body with blue cheeks, blue folded wings, and a long blue tail. The crown crest is a short crimson cap. Hooked pale bill and zygodactyl toes on the ground.",
    },
    {
        "slug": "platycercus-eximius",
        "title": "Platycercus eximius (Eastern Rosella)",
        "crest": "cap", "tail": 0.34, "bill": 0.068, "bill_r": 0.015,
        "hz": (1900.0, 2800.0), "lat": -35.45, "lon": 149.15, "elev": 580.0,
        "dimorphic": True, "primary_sex": "male",
        "tint": (0.75, 0.22, 0.16),
        "colors": {
            "body": (0.92, 0.78, 0.16), "breast": (0.78, 0.10, 0.12), "mantle": (0.16, 0.46, 0.18),
            "neck": (0.80, 0.12, 0.12), "cranium": (0.80, 0.12, 0.12), "face": (0.95, 0.95, 0.93),
            "crest_base": (0.78, 0.10, 0.11), "crest_mid": (0.72, 0.09, 0.10), "crest_tip": (0.66, 0.08, 0.09),
            "bill": (0.84, 0.80, 0.64), "mandible": (0.78, 0.72, 0.55), "wing": (0.15, 0.28, 0.68),
            "primary": (0.10, 0.16, 0.42), "tail": (0.18, 0.55, 0.28), "leg": (0.40, 0.34, 0.26),
            "eye": (0.06, 0.05, 0.04),
        },
        "male_note": "Red head, white cheeks, yellow belly, green scalloped back, and blue wings.",
        "female_note": "Same pattern, with a slightly greener crown and a smaller wing patch.",
        "blurb": "Red head and breast, white cheek patches, yellow belly, green back, and blue folded wings. Short crown cap, hooked bill, and ground-contact zygodactyl toes.",
    },
    {
        "slug": "cacatua-galerita",
        "title": "Cacatua galerita (Sulphur-crested Cockatoo)",
        "crest": "fan_forward", "tail": 0.30, "bill": 0.09, "bill_r": 0.026,
        "hz": (1800.0, 3400.0), "lat": -33.85, "lon": 151.21, "elev": 20.0,
        "dimorphic": False, "primary_sex": "adult",
        "tint": (0.93, 0.92, 0.86),
        "colors": {
            "body": (0.94, 0.93, 0.88), "breast": (0.96, 0.95, 0.90), "mantle": (0.90, 0.89, 0.84),
            "neck": (0.95, 0.94, 0.88), "cranium": (0.96, 0.95, 0.90), "face": (0.93, 0.92, 0.86),
            "crest_base": (0.95, 0.82, 0.16), "crest_mid": (0.98, 0.86, 0.12), "crest_tip": (0.93, 0.74, 0.10),
            "bill": (0.08, 0.08, 0.08), "mandible": (0.12, 0.11, 0.10), "wing": (0.90, 0.89, 0.82),
            "primary": (0.92, 0.72, 0.18), "tail": (0.90, 0.78, 0.28), "leg": (0.42, 0.24, 0.12),
            "eye": (0.08, 0.06, 0.05),
        },
        "male_note": "White plumage, forward yellow crest, and a black bill.",
        "female_note": "Same white and yellow pattern; the eye is often redder.",
        "blurb": "Large white cockatoo with a tall yellow crest swept forward and a black hooked bill. Pale yellow primary vanes and tail. Toes on the ground.",
    },
    {
        "slug": "eolophus-roseicapilla",
        "title": "Eolophus roseicapilla (Galah)",
        "crest": "short", "tail": 0.28, "bill": 0.078, "bill_r": 0.02,
        "hz": (1600.0, 2500.0), "lat": -34.05, "lon": 150.95, "elev": 180.0,
        "dimorphic": False, "primary_sex": "adult",
        "tint": (0.86, 0.52, 0.60),
        "colors": {
            "body": (0.90, 0.55, 0.64), "breast": (0.93, 0.58, 0.66), "mantle": (0.52, 0.54, 0.56),
            "neck": (0.91, 0.60, 0.66), "cranium": (0.94, 0.62, 0.68), "face": (0.96, 0.72, 0.76),
            "crest_base": (0.96, 0.74, 0.78), "crest_mid": (0.94, 0.68, 0.74), "crest_tip": (0.90, 0.60, 0.68),
            "bill": (0.72, 0.62, 0.55), "mandible": (0.68, 0.58, 0.52), "wing": (0.48, 0.50, 0.52),
            "primary": (0.14, 0.14, 0.16), "tail": (0.50, 0.52, 0.54), "leg": (0.52, 0.32, 0.16),
            "eye": (0.08, 0.06, 0.06),
        },
        "male_note": "Pink face, crown, and breast, grey back and wings, pale pink crest.",
        "female_note": "Same pink and grey pattern; the iris is often redder.",
        "blurb": "Pink head and underparts, grey mantle and folded wings, and a short pale crest. Hooked horn bill. Zygodactyl toes meet y = 0.",
    },
    {
        "slug": "cacatua-leadbeateri",
        "title": "Cacatua leadbeateri (Major Mitchell's Cockatoo)",
        "crest": "banded", "tail": 0.30, "bill": 0.082, "bill_r": 0.02,
        "hz": (1100.0, 1900.0), "lat": -33.1, "lon": 147.2, "elev": 220.0,
        "dimorphic": False, "primary_sex": "adult",
        "tint": (0.94, 0.78, 0.76),
        "colors": {
            "body": (0.96, 0.84, 0.82), "breast": (0.97, 0.80, 0.78), "mantle": (0.94, 0.90, 0.88),
            "neck": (0.96, 0.82, 0.80), "cranium": (0.97, 0.86, 0.84), "face": (0.98, 0.90, 0.88),
            "crest_base": (0.96, 0.88, 0.86), "crest_mid": (0.82, 0.10, 0.14), "crest_tip": (0.95, 0.78, 0.18),
            "bill": (0.78, 0.70, 0.58), "mandible": (0.72, 0.64, 0.52), "wing": (0.93, 0.90, 0.88),
            "primary": (0.90, 0.82, 0.78), "tail": (0.92, 0.78, 0.74), "leg": (0.46, 0.38, 0.32),
            "eye": (0.07, 0.05, 0.05),
        },
        "male_note": "Pale pink and white body with a scarlet-and-yellow banded crest.",
        "female_note": "Same banded crest; the bill is sometimes slightly narrower.",
        "blurb": "Pale pink cockatoo. The raised crest is white at the base, scarlet through the middle, and yellow at the tip. Hooked pale bill and ground-contact toes.",
    },
    {
        "slug": "trichoglossus-moluccanus",
        "title": "Trichoglossus moluccanus (Rainbow Lorikeet)",
        "crest": "cap", "tail": 0.32, "bill": 0.07, "bill_r": 0.016,
        "hz": (2800.0, 4200.0), "lat": -27.47, "lon": 153.02, "elev": 15.0,
        "dimorphic": False, "primary_sex": "adult",
        "tint": (0.16, 0.48, 0.28),
        "colors": {
            "body": (0.18, 0.32, 0.72), "breast": (0.95, 0.46, 0.08), "mantle": (0.12, 0.48, 0.20),
            "neck": (0.20, 0.55, 0.28), "cranium": (0.14, 0.32, 0.74), "face": (0.92, 0.42, 0.10),
            "crest_base": (0.16, 0.50, 0.24), "crest_mid": (0.14, 0.42, 0.22), "crest_tip": (0.18, 0.36, 0.62),
            "bill": (0.78, 0.12, 0.10), "mandible": (0.70, 0.16, 0.12), "wing": (0.10, 0.42, 0.18),
            "primary": (0.08, 0.28, 0.16), "tail": (0.55, 0.75, 0.16), "leg": (0.40, 0.34, 0.26),
            "eye": (0.08, 0.06, 0.05),
        },
        "male_note": "Blue head, green back, orange breast, blue belly, and a red bill.",
        "female_note": "Same rainbow pattern; the sexes are not separable in the field.",
        "blurb": "Blue head, orange breast and face, blue belly, green mantle and folded wings, yellow-green tail, and a red hooked bill. Short crown cap. Toes on the ground.",
    },
    {
        "slug": "alisterus-scapularis",
        "title": "Alisterus scapularis (Australian King-Parrot)",
        "crest": "cap", "tail": 0.42, "bill": 0.08, "bill_r": 0.018,
        "hz": (2600.0, 3500.0), "lat": -30.35, "lon": 152.75, "elev": 480.0,
        "dimorphic": True, "primary_sex": "male",
        "tint": (0.70, 0.12, 0.12),
        "colors": {
            "body": (0.75, 0.08, 0.10), "breast": (0.80, 0.10, 0.12), "mantle": (0.10, 0.42, 0.16),
            "neck": (0.72, 0.10, 0.12), "cranium": (0.78, 0.09, 0.11), "face": (0.74, 0.10, 0.12),
            "crest_base": (0.76, 0.09, 0.11), "crest_mid": (0.62, 0.08, 0.10), "crest_tip": (0.16, 0.40, 0.18),
            "bill": (0.78, 0.14, 0.12), "mandible": (0.70, 0.16, 0.12), "wing": (0.08, 0.38, 0.16),
            "primary": (0.06, 0.26, 0.14), "tail": (0.10, 0.32, 0.58), "leg": (0.40, 0.34, 0.26),
            "eye": (0.08, 0.05, 0.04),
        },
        "male_note": "Scarlet head and underparts, green back and wings, blue tail, red bill.",
        "female_note": "Green head and breast, red belly, and a dark bill.",
        "blurb": "Modelled male: scarlet head and underparts, green mantle and folded wings, long blue tail, and a red hooked bill. Short crown. Zygodactyl toes at y = 0.",
    },
    {
        "slug": "calyptorhynchus-banksii",
        "title": "Calyptorhynchus banksii (Red-tailed Black-Cockatoo)",
        "crest": "helmet", "tail": 0.40, "bill": 0.13, "bill_r": 0.032,
        "hz": (700.0, 1400.0), "lat": -15.6, "lon": 128.7, "elev": 80.0,
        "dimorphic": True, "primary_sex": "male",
        "tint": (0.08, 0.08, 0.08),
        "colors": {
            "body": (0.07, 0.07, 0.08), "breast": (0.09, 0.09, 0.10), "mantle": (0.05, 0.05, 0.06),
            "neck": (0.08, 0.08, 0.09), "cranium": (0.06, 0.06, 0.07), "face": (0.10, 0.10, 0.11),
            "crest_base": (0.08, 0.08, 0.09), "crest_mid": (0.06, 0.06, 0.07), "crest_tip": (0.12, 0.12, 0.13),
            "bill": (0.62, 0.48, 0.28), "mandible": (0.54, 0.40, 0.22), "wing": (0.06, 0.06, 0.07),
            "primary": (0.04, 0.04, 0.05), "tail": (0.78, 0.10, 0.08), "leg": (0.55, 0.52, 0.48),
            "eye": (0.10, 0.08, 0.07),
        },
        "male_note": "Glossy black with solid red tail panels and a heavy grey bill.",
        "female_note": "Black with yellow spots on the head and wings and an orange-yellow barred tail.",
        "blurb": "Large black cockatoo. The modelled male has a heavy hooked bill, a short crest, and a long tail with red panels. Folded wing joints and zygodactyl toes on the ground.",
    },
    {
        "slug": "zanda-funerea",
        "title": "Zanda funerea (Yellow-tailed Black-Cockatoo)",
        "crest": "helmet", "tail": 0.48, "bill": 0.125, "bill_r": 0.03,
        "hz": (550.0, 1200.0), "lat": -35.55, "lon": 148.72, "elev": 900.0,
        "dimorphic": True, "primary_sex": "male",
        "tint": (0.10, 0.09, 0.08),
        "colors": {
            "body": (0.10, 0.09, 0.08), "breast": (0.12, 0.11, 0.10), "mantle": (0.07, 0.06, 0.06),
            "neck": (0.11, 0.10, 0.09), "cranium": (0.08, 0.07, 0.07), "face": (0.92, 0.78, 0.14),
            "crest_base": (0.10, 0.09, 0.08), "crest_mid": (0.12, 0.11, 0.10), "crest_tip": (0.90, 0.76, 0.16),
            "bill": (0.58, 0.44, 0.24), "mandible": (0.50, 0.36, 0.20), "wing": (0.08, 0.07, 0.07),
            "primary": (0.14, 0.13, 0.10), "tail": (0.92, 0.74, 0.12), "leg": (0.58, 0.55, 0.50),
            "eye": (0.08, 0.07, 0.06),
        },
        "male_note": "Dusky black, small yellow cheek, yellow tail panels, and a dark bill.",
        "female_note": "Larger yellow cheek patch and a paler bill.",
        "blurb": "Long-tailed black cockatoo with a yellow cheek patch, yellow tail panels, a heavy hooked bill, and a short crest. Toes contact the ground.",
    },
    {
        "slug": "melopsittacus-undulatus",
        "title": "Melopsittacus undulatus (Budgerigar)",
        "crest": "cap", "tail": 0.40, "bill": 0.055, "bill_r": 0.014,
        "hz": (3200.0, 4800.0), "lat": -23.6, "lon": 133.6, "elev": 450.0,
        "dimorphic": False, "primary_sex": "wild_adult",
        "tint": (0.25, 0.62, 0.22),
        "colors": {
            "body": (0.22, 0.64, 0.22), "breast": (0.78, 0.84, 0.22), "mantle": (0.12, 0.13, 0.12),
            "neck": (0.84, 0.78, 0.20), "cranium": (0.93, 0.86, 0.22), "face": (0.25, 0.45, 0.82),
            "crest_base": (0.90, 0.80, 0.18), "crest_mid": (0.20, 0.20, 0.18), "crest_tip": (0.88, 0.78, 0.16),
            "bill": (0.86, 0.78, 0.28), "mandible": (0.80, 0.72, 0.30), "wing": (0.86, 0.76, 0.18),
            "primary": (0.10, 0.10, 0.11), "tail": (0.22, 0.42, 0.78), "leg": (0.55, 0.48, 0.32),
            "eye": (0.06, 0.05, 0.04),
        },
        "male_note": "Wild type: yellow head, black scalloped wings and crown bars, blue cheek spots, green body, blue tail.",
        "female_note": "Same wild pattern; the cere is brown rather than blue.",
        "blurb": "Small wild-type budgerigar. Yellow head, blue cheek spots, green body, black-and-yellow folded wings, and a long blue tail. Tiny hooked bill and toes at y = 0.",
    },
]


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    body, span, mass = dims_of(trait)
    parts = lift_to_ground(build_parrot(body, span, spec))
    validate_parts(spec["slug"], parts)
    tri_estimate = 0
    for part in parts:
        rings = part[3]
        arity = len(rings[0])
        if arity < 16 or arity > 24:
            raise RuntimeError(f"{spec['slug']} {part[0]} ring arity {arity} is outside 16..24")
        tri_estimate += 2 * arity * (len(rings) - 1) * 3 + 2 * arity
    if tri_estimate < 12000:
        raise RuntimeError(f"{spec['slug']} estimated triangles {tri_estimate} are below 12000")
    names = trait["identifiers"]["ala_namematching"]
    index = {part[0]: i for i, part in enumerate(parts)}
    share = max(mass / max(len(parts), 1), 1e-6)
    joints = []
    for part in parts:
        key = part[0]
        parent = part[1]
        joints.append((key, None if parent is None else index[parent], swing_for(key), bone_len(part), share))
    low_toes = min(part_bounds(part)[2] for part in parts if part[0].startswith("toes_"))
    if low_toes > 0.004:
        raise RuntimeError(f"{spec['slug']} toes float at y={low_toes}")
    return {
        "slug": spec["slug"],
        "title": spec["title"],
        "scientific": trait["scientific_name"],
        "vernacular": trait["vernacular_en"],
        "family": names.get("family") or "",
        "order": names.get("order") or "Psittaciformes",
        "blurb": spec["blurb"],
        "parts": parts,
        "joints": joints,
        "mass": mass,
        "body_m": body,
        "span_m": span,
        "tint": spec["tint"],
        "seed": 19000 + sum(ord(ch) for ch in spec["slug"]),
        "hz": spec["hz"],
        "lat": spec["lat"],
        "lon": spec["lon"],
        "elev": spec["elev"],
        "clips": CLIPS,
        "triggers": TRIGGERS,
        "morphs": MORPHS,
        "dimorphic": spec["dimorphic"],
        "primary_sex": spec["primary_sex"],
        "male_note": spec["male_note"],
        "female_note": spec["female_note"],
        "crest": spec["crest"],
        "leg_upper": body * 0.16,
        "leg_lower": body * 0.12,
    }


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    lines = [
        f"// {model['title']}",
        "// TR-04 psittacine. +Y up, +Z forward (bill). Zygodactyl talons contact y=0.",
        "// 16..20-point tangent-framed cubic lofts, samples 3, 20% joint collars.",
        "// Teardrop torso, hooked bill, crest, layered wing vanes, graduated rectrices.",
        "// Feather surface is principled_v2 roughness 0.50 (barbule scatter). MAT1 binding requires coat_weight 0, thin_film_nm 0, ior 1.5.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for part in model["parts"]:
        if part[2] == "sphere":
            continue
        key = part[0]
        secs = sections_for(part)
        body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
        lines.append(
            f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:3,caps:true}});'
        )
    part_bits = []
    for part in model["parts"]:
        key, _parent, kind, geom, rgb, rough, metal, _semantic = part
        # Meshes stay in world space. Parent indices live on the SKL2 joints.
        # Parenting a loft to a translated sphere shifts the child off the skull.
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        sem = f'{sem_id(key)}#{key}'
        if kind == "sphere":
            cx, cy, cz, radius = geom
            part_bits.append(
                "{"
                f'key:"{key}",shape:"sphere",radius:{n(radius)},'
                f"translation:[{n(cx)},{n(cy)},{n(cz)}],scale:[1.0,1.0,1.0],"
                f'semantic_id:"{sem}",color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:"smooth"'
                "}"
            )
        else:
            part_bits.append(
                "{"
                f'key:"{key}",mesh:m_{key},semantic_id:"{sem}",'
                f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
                "}"
            )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 512, seed: {int(model['seed'])}, tint: [0.970000,0.960000,0.940000], contrast: 0.28, relief: 0.004,",
        "    bands: [8, 3], band_strength: 0.32, roughness: 0.50, metallic: 0.0",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        "base_color: [1.000000,1.000000,1.000000],",
        "    roughness: 0.50, metallic: 0.0, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:230"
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
    falloff = max(0.01, model["body_m"] * 0.22)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#synsacrum", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.0004, model["body_m"] * 0.012)
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index != 2 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},{n(delta * 0.2)}]}},'
            f"{{vertex:{morph_index + 3},position_m:[{n(delta * 0.15)},{n(sign * delta * 0.4)},0.0]}}]"
            "}"
        )
    female_mass = max(model["mass"] * 0.94, 1e-4)
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#synsacrum", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_female = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(female_mass)}, rest_height_m: {n(model['body_m'] * 0.4)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.0004, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_male = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(model['mass'])}, rest_height_m: {n(model['body_m'] * 0.4)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.0004, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    for trigger in model["triggers"]:
        anchor = "mandible" if "forage" in trigger else "toes_fore_l" if "perch" in trigger else "crest_mid" if "call" in trigger else "synsacrum"
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#PsittacineAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        "        length_m: [0.020000, 1.800000],",
        "        width_m: [0.015000, 1.600000],",
        "        height_m: [0.015000, 1.200000],",
        "        mass_kg: [0.005000, 2.000000]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_female.mesh, mass_kg: {n(female_mass)} }},",
        f"        {{ mesh: pheno_male.mesh, mass_kg: {n(model['mass'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 1.0, stage: 0, crown_scale: 0.15, trunk_scale: 0.15, lai_multiplier: 0.1 },",
        "        { age_days: 30.0, stage: 1, crown_scale: 0.55, trunk_scale: 0.5, lai_multiplier: 0.4 },",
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
        f'        graph_iri: "{entity}#socket_perch_socket_beak",',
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
            f'name:"{clip}",start_time:{n(index * 0.25)},end_time:{n(1.4 + index * 0.08)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.03 + index * 0.008)},0.0],transition:\"sine\""
            "}"
        )
    scale = max(model["body_m"], 0.05)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.15)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(scale * 0.2)}, inv_mass: 0.0 }},',
        f'        {{ id: "body", position: [0.0, {n(scale * 0.35)}, {n(scale * 0.1)}], velocity: [0.0, 0.0, 0.01], radius: {n(scale * 0.12)}, inv_mass: 1.5 }}',
        "    ],",
        "    area_override: { bounds_min: [-2.0, -0.5, -2.0], bounds_max: [2.0, 2.0, 2.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.3, wind: [0.4, 0.0, 0.1] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.35, value: [0.0, {n(scale * 0.04)}, {n(scale * 0.02)}] }},",
        "        { time: 0.8, value: [0.15, 0.0, 0.0] },",
        "        { time: 1.2, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(scale * 0.2)}, 0.0], target: [{n(scale * 0.05)}, 0.0, {n(scale * 0.04)}], pole: [0.0, {n(scale * 0.12)}, 0.05],",
        f"    upper_length: {n(model['leg_upper'])}, lower_length: {n(model['leg_lower'])}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.001, 0.002], curr_rotation: [0.0, 0.03, 0.0, 0.9995], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 800, max_error: 0.004 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 260, max_error: 0.012 });',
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
        f"    origin: [{n(-scale)}, 0.0, {n(-scale)}], voxel_size: {n(max(0.02, scale * 0.35))}, grid_dims: [3, 3, 3], epoch_s: 1554076800.0,",
        "    sources: [{",
        f"        position: [0.0, {n(scale * 0.35)}, {n(scale * 0.1)}], e_amplitude: [8.0, 4.0, 5.0],",
        "        wavelength_nm: 580.0, phase: 0.1, stokes: [0.10, 0.02, 0.03]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 18.0, mu_r: 1.0, conductivity_s_per_m: 0.35, model: "psittacine_feather_bioelectric", label: "{slug} feather emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.8 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 3600, amplitude: 0.18 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 2400, amplitude: 0.10 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(model["hz"][0])
        + ", q: 1.6, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.75, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.05 },",
        "        { audio: tone_high, gain: 0.4, offset_seconds: 0.04, fade_in_seconds: 0.0, fade_out_seconds: 0.04 }",
        "    ],",
        "    master_gain: 0.5",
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
        "let _chain_used = [ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti];",
        "",
    ]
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
        mechanism_state: "perch_idle_look",
        body_plan: "psittacine",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 1.4 * time_s);
    let hop = clamp(speed_ms / 0.8, 0.0, 1.0);
    let crest = 0.5 + 0.5 * math.sin(two_pi * 0.7 * time_s);
    return {{
        morph_syrinx_inflate: breath,
        morph_crest_raise: crest,
        morph_plumage_ruffle: clamp(wind_ms / 8.0, 0.0, 1.0),
        clip_weight_perch: 1.0 - hop,
        clip_weight_forage_or_flight: hop,
        wind_ms: clamp(wind_ms, 0.0, 16.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 28.0 {{ 1.0 }} else {{ 0.0 }};
    let forage = if distance_m < 1.5 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        takeoff_on_approach: near_actor,
        seed_or_blossom_forage: forage,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        flock_chorus_blend: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(satiety_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "fauna",
        load_01: clamp(satiety_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} psittacine toes at y=0; crest, hook bill, folded wing joints; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.05, 0.4, 1.2);
let sample_trigger = on_trigger(1.0, 8.0);
let sample_macro = on_macro(1.0, 0.6);
let sample_summary = summarize_observation(0.5, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    dimorphic = "true" if model["dimorphic"] else "false"
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:PsittacineSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix twin: <https://ecopunk.org/ontology/twin#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:PsittacineSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "psittacine" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:wingspanM "{model["span_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "zygodactyl_toe_y_0" ;
    eco:nonViolent true ;
    eco:crestStyle "{model["crest"]}" ;
    eco:hasSocket <{entity}#socket_perch> ;
    eco:hasSocket <{entity}#socket_beak> ;
    twin:hasFamilyManifest <{entity}#twin-family> .

<{entity}#twin-family> a twin:TwinFamilyManifest ;
    twin:primaryPhenotype "{model["primary_sex"]}" ;
    twin:dimorphic {dimorphic} ;
    twin:sexMorph <{entity}#sex-male> , <{entity}#sex-female> .

<{entity}#sex-male> a twin:SexMorph ; twin:sex "male" ; twin:note "{model["male_note"]}" .
<{entity}#sex-female> a twin:SexMorph ; twin:sex "female" ; twin:note "{model["female_note"]}" .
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
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.75, 0.05), 5)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.4, "looping": True, "stride_m": round(model["body_m"] * 0.25, 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["kinematics_animation"]["morph_targets"] = [f"morph_{name}" for name in model["morphs"]]
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 28.0, "kind": "fauna_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:BranchPerch", "id": "socket_perch", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:BeakForage", "id": "socket_beak", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-call.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.call"
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    plenum["twin_family_manifest"] = {
        "schema": "TwinFamilyManifest/v1",
        "primary_phenotype": model["primary_sex"],
        "dimorphic": model["dimorphic"],
        "sex_morphs": [
            {"id": "male", "note": model["male_note"]},
            {"id": "female", "note": model["female_note"]},
        ],
    }
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size is the adult midpoint in the public trait cache (body {model["body_m"]} m, wingspan {model["span_m"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Basal zygodactyl toe contact on y = 0.0 m, +Y up, +Z forward toward the bill. Separate joints: crest chain, hooked maxilla and mandible, humerus, ulna, primary vane, tail fan, and opposing fore and rear toes.

Modelled phenotype: {model["primary_sex"]}. Male: {model["male_note"]} Female: {model["female_note"]}

Per-part plumage colours are the diagnostic surface. The feather map is only a light grain so it does not dye the cheeks, wings, tail, or crest.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, selfhood, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    base = scaffold.render_manifest_yaml(model["slug"], "biosphere", model["title"])
    male = json.dumps(model["male_note"])
    female = json.dumps(model["female_note"])
    extra = f"""twin_family_manifest:
  schema: "TwinFamilyManifest/v1"
  primary_phenotype: "{model["primary_sex"]}"
  dimorphic: {str(model["dimorphic"]).lower()}
  sex_morphs:
    - id: "male"
      note: {male}
    - id: "female"
      note: {female}
"""
    return base + extra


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
    claims["body_plan"] = "psittacine"
    claims["primary_phenotype"] = model["primary_sex"]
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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-6000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-2000:])


def _crc32c(data: bytes) -> int:
    # Castagnoli, reflected. Matches qualia container_10d::crc32c and the HMC header.
    crc = 0xFFFFFFFF
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82F63B78 & -(crc & 1))
    return crc ^ 0xFFFFFFFF


def _section_table(data: bytes):
    if len(data) < 64 or data[0:4] != b"10d\x00":
        raise RuntimeError("not a 10d container")
    sec_off, sec_cnt = struct.unpack_from("<II", data, 56)
    rows = []
    for i in range(sec_cnt):
        base = sec_off + i * 24
        stype, _tier, _res, boff, blen, _stride, _ecnt, crc = struct.unpack_from("<BBHIIIII", data, base)
        rows.append({"index": i, "base": base, "type": stype, "offset": boff, "length": blen, "crc": crc})
    return rows


def _surface_slice(data: bytes):
    for row in _section_table(data):
        if row["type"] == 12:
            payload = data[row["offset"]: row["offset"] + row["length"]]
            if not payload.startswith(b"SRD1"):
                raise RuntimeError("SurfaceReading is not SRD1")
            return row, payload
    raise RuntimeError("missing SurfaceReading")


def _reseal_10d(data: bytearray) -> None:
    data[52:56] = b"\x00\x00\x00\x00"
    struct.pack_into("<I", data, 52, _crc32c(bytes(data)))


def _cbor_read(blob: bytes, index: int):
    if index >= len(blob):
        raise RuntimeError("truncated CBOR")
    major = blob[index] >> 5
    additional = blob[index] & 0x1F
    index += 1
    if additional < 24:
        argument = additional
    elif additional == 24:
        argument = blob[index]
        index += 1
    elif additional == 25:
        argument = struct.unpack_from(">H", blob, index)[0]
        index += 2
    elif additional == 26:
        argument = struct.unpack_from(">I", blob, index)[0]
        index += 4
    elif additional == 27:
        argument = struct.unpack_from(">Q", blob, index)[0]
        index += 8
    else:
        raise RuntimeError(f"unsupported CBOR additional {additional}")
    if major == 0:
        return argument, index
    if major == 1:
        return -1 - argument, index
    if major == 2:
        end = index + argument
        return blob[index:end], end
    if major == 3:
        end = index + argument
        return blob[index:end].decode("utf-8"), end
    if major == 4:
        items = []
        for _ in range(argument):
            item, index = _cbor_read(blob, index)
            items.append(item)
        return items, index
    if major == 5:
        pairs = []
        for _ in range(argument):
            key, index = _cbor_read(blob, index)
            value, index = _cbor_read(blob, index)
            pairs.append((key, value))
        return pairs, index
    if major == 6:
        return _cbor_read(blob, index)
    if major == 7 and additional == 22:
        return None, index
    if major == 7 and additional == 20:
        return False, index
    if major == 7 and additional == 21:
        return True, index
    raise RuntimeError(f"unsupported CBOR major {major}")


def _hmc_entries(data: bytes):
    if data[:4] != b"QBDL":
        raise RuntimeError("hmc magic is not QBDL")
    index_off, index_len, total, stored_crc = struct.unpack_from("<QQQI", data, 12)
    if total != len(data):
        raise RuntimeError("hmc total_length does not match the file")
    zeroed = bytearray(data)
    zeroed[36:40] = b"\x00\x00\x00\x00"
    if _crc32c(bytes(zeroed)) != stored_crc:
        raise RuntimeError("hmc header crc mismatch before patch")
    blob = data[index_off:index_off + index_len]
    if not blob or blob[0] >> 5 != 4:
        raise RuntimeError("hmc index major is not an array")
    additional = blob[0] & 0x1F
    index = 1
    if additional < 24:
        count = additional
    elif additional == 24:
        count = blob[1]
        index = 2
    else:
        raise RuntimeError("hmc index array length is wider than expected")
    entries = []
    for _ in range(count):
        if blob[index] >> 5 != 5:
            raise RuntimeError("hmc entry is not a CBOR map")
        map_additional = blob[index] & 0x1F
        index += 1
        if map_additional >= 24:
            raise RuntimeError("hmc entry map is larger than an immediate count")
        fields = {}
        order = []
        for _pair in range(map_additional):
            key, index = _cbor_read(blob, index)
            value, index = _cbor_read(blob, index)
            if key == "sha256":
                if (
                    not isinstance(value, list)
                    or len(value) != 32
                    or any(not isinstance(item, int) or item < 0 or item > 255 for item in value)
                ):
                    raise RuntimeError("hmc sha256 is not 32 integer bytes")
                value = bytes(value)
            order.append(key)
            fields[key] = value
        if "sha256" not in fields or "key" not in fields:
            raise RuntimeError("hmc entry is missing key or sha256")
        fields["_order"] = order
        entries.append(fields)
    if index != len(blob):
        raise RuntimeError("hmc index decoder did not consume the footer")
    return entries


def _cbor_uint(value: int) -> bytes:
    if value < 24:
        return bytes([value])
    if value < 256:
        return bytes([0x18, value])
    if value < 65536:
        return bytes([0x19]) + struct.pack(">H", value)
    if value < 2**32:
        return bytes([0x1A]) + struct.pack(">I", value)
    return bytes([0x1B]) + struct.pack(">Q", value)


def _cbor_text(value: str) -> bytes:
    raw = value.encode("utf-8")
    if len(raw) < 24:
        return bytes([0x60 + len(raw)]) + raw
    if len(raw) < 256:
        return bytes([0x78, len(raw)]) + raw
    raise RuntimeError("HMC text field is too long to re-encode")


def _cbor_bytes(value: bytes) -> bytes:
    if len(value) < 24:
        return bytes([0x40 + len(value)]) + value
    if len(value) < 256:
        return bytes([0x58, len(value)]) + value
    if len(value) < 65536:
        return bytes([0x59]) + struct.pack(">H", len(value)) + value
    raise RuntimeError("HMC byte field is too long to re-encode")


def _cbor_value(value) -> bytes:
    if value is None:
        return b"\xf6"
    if value is False:
        return b"\xf4"
    if value is True:
        return b"\xf5"
    if isinstance(value, int) and not isinstance(value, bool):
        if value < 0:
            raise RuntimeError("negative HMC index integer is not re-encoded")
        return _cbor_uint(value)
    if isinstance(value, str):
        return _cbor_text(value)
    if isinstance(value, (bytes, bytearray)):
        if len(value) == 32:
            # Serde encodes Vec<u8> as an array of integers, which is how sha256 is stored.
            body = b"".join(_cbor_uint(byte) for byte in value)
            return bytes([0x98, 32]) + body
        return _cbor_bytes(value)
    if isinstance(value, list):
        body = b"".join(_cbor_value(item) for item in value)
        if len(value) < 24:
            return bytes([0x80 + len(value)]) + body
        if len(value) < 256:
            return bytes([0x98, len(value)]) + body
        raise RuntimeError("HMC index array is too large")
    raise RuntimeError(f"unsupported HMC index value {type(value).__name__}")


def _encode_hmc_index(entries: list) -> bytes:
    rows = []
    for entry in entries:
        pairs = []
        for key in entry["_order"]:
            pairs.append(_cbor_text(key) + _cbor_value(entry[key]))
        if len(pairs) >= 24:
            raise RuntimeError("HMC entry map is too wide")
        rows.append(bytes([0xA0 + len(pairs)]) + b"".join(pairs))
    if len(rows) < 24:
        return bytes([0x80 + len(rows)]) + b"".join(rows)
    if len(rows) < 256:
        return bytes([0x98, len(rows)]) + b"".join(rows)
    raise RuntimeError("HMC index has too many entries")


def _align_pad(buf: bytearray, align: int) -> None:
    extra = (-len(buf)) % align
    if extra:
        buf.extend(b"\x00" * extra)


def sync_hmc_from_dist(hmc_path: Path, dist: Path) -> None:
    """Refresh same-length payloads and publish pelage maps under textures/sha256 keys."""
    original = hmc_path.read_bytes()
    entries = _hmc_entries(original)
    flags = struct.unpack_from("<H", original, 6)[0]
    align = 4096 if flags & 1 else 64
    index_off = struct.unpack_from("<Q", original, 12)[0]
    data = bytearray(original)
    changed = 0
    for entry in entries:
        key = entry["key"]
        if not isinstance(key, str) or not key.startswith("outputs/"):
            continue
        path = dist / key[len("outputs/"):]
        if not path.is_file():
            continue
        new = path.read_bytes()
        offset = int(entry["offset"])
        length = int(entry["length"])
        current = bytes(data[offset:offset + length])
        if current == new:
            continue
        if len(new) != length:
            raise RuntimeError(f"{key} changed length {length} -> {len(new)}; refusing to repack the HMC")
        data[offset:offset + length] = new
        entry["sha256"] = hashlib.sha256(new).digest()
        changed += 1
    prefix = bytearray(data[:index_off])
    known = {entry["key"] for entry in entries}
    for name in ("pelage-albedo.png", "pelage-normal.png", "pelage-orm.png"):
        blob = (dist / name).read_bytes()
        digest = hashlib.sha256(blob).digest()
        key = "textures/sha256/" + digest.hex()
        if key in known:
            continue
        _align_pad(prefix, align)
        offset = len(prefix)
        prefix.extend(blob)
        entries.append(
            {
                "key": key,
                "kind": "image/png",
                "offset": offset,
                "length": len(blob),
                "sha256": digest,
                "_order": ["key", "kind", "offset", "length", "sha256"],
            }
        )
        known.add(key)
        changed += 1
    if changed < 1:
        raise RuntimeError(f"{hmc_path.name} had no plumage payload to refresh")
    _align_pad(prefix, align)
    index_at = len(prefix)
    index = _encode_hmc_index(entries)
    prefix.extend(index)
    struct.pack_into("<I", prefix, 8, len(entries))
    struct.pack_into("<Q", prefix, 12, index_at)
    struct.pack_into("<Q", prefix, 20, len(index))
    struct.pack_into("<Q", prefix, 28, len(prefix))
    prefix[36:40] = b"\x00\x00\x00\x00"
    struct.pack_into("<I", prefix, 36, _crc32c(bytes(prefix)))
    hmc_path.write_bytes(prefix)
    checked = _hmc_entries(prefix)
    for entry in checked:
        offset = int(entry["offset"])
        length = int(entry["length"])
        digest = hashlib.sha256(prefix[offset:offset + length]).digest()
        if digest != entry["sha256"]:
            raise RuntimeError(f"hmc hash mismatch after patch for {entry['key']}")
    if not any(str(entry["key"]).startswith("textures/sha256/") for entry in checked):
        raise RuntimeError(f"{hmc_path.name} is missing content-addressed pelage textures")


def transplant_part_colors(dist: Path, slug: str) -> None:
    """Copy assembly vertex colours onto the produced meshes.

    compile_10d_pbr samples one albedo, so the orthographic preview was a single
    tint and the blue cheeks, wings, and crest disappeared. The assembly
    container still has per-part SurfaceReading in the same vertex order.
    Payload length is unchanged, so SKL2, MRP1, EONT, UV01, and MAT1 stay put.
    """
    donor_path = dist / "_part-colors.10d"
    donor = donor_path.read_bytes()
    _drow, colors = _surface_slice(donor)
    distinct = {colors[i:i + 3] for i in range(8, len(colors), 4)}
    if len(distinct) < 3:
        raise RuntimeError(f"{slug} assembly plumage has fewer than 3 colours")
    patched = 0
    for path in sorted(dist.rglob("*.10d")):
        if path.name == "_part-colors.10d":
            continue
        raw = bytearray(path.read_bytes())
        try:
            row, payload = _surface_slice(raw)
        except RuntimeError:
            continue
        if len(payload) != len(colors):
            continue
        start = row["offset"]
        raw[start:start + len(colors)] = colors
        struct.pack_into("<I", raw, row["base"] + 20, _crc32c(colors))
        _reseal_10d(raw)
        path.write_bytes(raw)
        patched += 1
    if patched < 1:
        raise RuntimeError(f"{slug} part-color transplant matched no mesh")
    pbr = dist / f"{slug}-pbr.10d"
    _prow, preview = _surface_slice(pbr.read_bytes())
    if preview != colors:
        raise RuntimeError(f"{slug} preview surface colors were not replaced")
    donor_path.unlink()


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
    run_cmd(
        [
            str(SYNTH),
            "preview",
            "--asset",
            str(asset),
            "--out",
            str(out),
        ],
        timeout=300,
    )
    previews = root / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    emitted = set()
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
            emitted.add(name)
    for name in ("turnaround.png", "blueprint.svg"):
        if name in emitted:
            continue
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
    run_dir = RUNS / f"tw19-{slug}-{stamp}"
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
            "exhibit",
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
    dist = root / "dist"
    sync_hmc_from_dist(dist / f"{slug}.hmc", dist)
    hmc_size = (dist / f"{slug}.hmc").stat().st_size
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
    if not wanted and len(models) != 11:
        raise SystemExit("catalog is not 11 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-19 parrot and cockatoo repositories")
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
