#!/usr/bin/env python3
"""TW-27: eight standalone wildflower and fungal repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. The generator
script stays here. Produce/preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit.

Roots and mycelium are subterranean (y < 0). The root collar or mycelial
core sits on the basal datum y = 0. No host log or neighbouring plant is baked.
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
    grow_arc,
    leaf_width,
    loft_sections,
    oriented_blade_sections,
    pileus_funnel_sections,
    add as vadd,
    mul as vmul,
    norm as vnorm,
)

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-27"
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


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.55, metal=0.0):
    x0, x1 = _span(xa, xb, 0.0002)
    y0, y1 = _span(ya, yb, 0.00015)
    z0, z1 = _span(za, zb, 0.0002)
    parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.5, metal=0.0):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    length = math.sqrt(dx * dx + dy * dy + dz * dz)
    if length < 0.0005:
        bz = az + 0.0005
    rad = max(0.00012, float(radius))
    parts.append(_tube(key, parent, (ax, ay, az, bx, by, bz, rad, rad * 0.86), rgb, rough, metal, semantic))


def add_ray(parts, key, parent, origin, length, yaw, pitch, radius, rgb, semantic, rough=0.48):
    ox, oy, oz = origin
    cp, sp = math.cos(pitch), math.sin(pitch)
    cy, sy = math.cos(yaw), math.sin(yaw)
    dist = max(0.0006, float(length))
    end = (ox + cp * sy * dist, oy + sp * dist, oz + cp * cy * dist)
    add_tube(parts, key, parent, origin, end, radius, rgb, semantic, rough, 0.0)


def add_root_collar(parts, radius, height, color):
    r = max(0.003, radius)
    h = max(0.004, height)
    add_box(parts, "root_collar", None, -r, r, 0.0, h, -r, r, color, "root_collar", 0.84, 0.0)


def add_root_fan(parts, depth, spread, radius, color):
    depth = max(0.01, depth)
    spread = max(0.02, spread)
    rad = max(0.001, radius)
    soil = color
    add_tube(parts, "taproot", "root_collar", (0.0, 0.0, 0.0), (0.01, -depth, 0.01), rad * 1.15, soil, "taproot", 0.86, 0.0)
    dirs = (
        ("e", 1.0, 0.0),
        ("w", -1.0, 0.0),
        ("n", 0.0, 1.0),
        ("s", 0.0, -1.0),
        ("ne", 0.72, 0.72),
        ("nw", -0.72, 0.72),
    )
    for name, x, z in dirs:
        norm = math.hypot(x, z) or 1.0
        x, z = x / norm, z / norm
        add_tube(
            parts,
            f"lateral_root_{name}",
            "root_collar",
            (x * rad, -0.004, z * rad),
            (x * spread, -depth * 0.72, z * spread),
            rad * 0.72,
            soil,
            "lateral_root",
            0.84,
            0.0,
        )


def add_mycelium(parts, spread, depth, color):
    spread = max(0.012, spread)
    depth = max(0.004, depth)
    rad = max(0.00045, spread * 0.035)
    add_box(parts, "mycelium_core", None, -rad * 2.2, rad * 2.2, 0.0, rad * 2.4, -rad * 2.2, rad * 2.2, color, "mycelium_core", 0.8, 0.0)
    dirs = (
        ("e", 1.0, 0.0),
        ("w", -1.0, 0.0),
        ("n", 0.0, 1.0),
        ("s", 0.0, -1.0),
        ("ne", 0.7, 0.7),
        ("nw", -0.7, 0.7),
        ("se", 0.7, -0.7),
        ("sw", -0.7, -0.7),
    )
    for name, x, z in dirs:
        norm = math.hypot(x, z) or 1.0
        x, z = x / norm, z / norm
        add_tube(
            parts,
            f"hypha_{name}",
            "mycelium_core",
            (x * rad, -0.002, z * rad),
            (x * spread, -depth, z * spread),
            rad * 0.85,
            color,
            "mycelium_hypha",
            0.74,
            0.0,
        )
        add_tube(
            parts,
            f"hypha_{name}_tip",
            f"hypha_{name}",
            (x * spread * 0.62, -depth * 0.78, z * spread * 0.62),
            (x * spread * 0.92 + z * spread * 0.28, -depth * 0.9, z * spread * 0.92 - x * spread * 0.22),
            rad * 0.55,
            color,
            "mycelium_hypha",
            0.74,
            0.0,
        )
    add_tube(
        parts,
        "hypha_cross_ew",
        "hypha_e",
        (spread * 0.48, -depth * 0.62, 0.0),
        (-spread * 0.46, -depth * 0.7, spread * 0.04),
        rad * 0.5,
        color,
        "mycelium_anastomosis",
        0.7,
        0.0,
    )
    add_tube(
        parts,
        "hypha_cross_ns",
        "hypha_n",
        (0.0, -depth * 0.5, spread * 0.42),
        (spread * 0.05, -depth * 0.66, -spread * 0.4),
        rad * 0.5,
        color,
        "mycelium_anastomosis",
        0.7,
        0.0,
    )


def add_mushroom(parts, prefix, parent, base, height, cap_r, cap_color, gill_color, stipe_color, brims, gills):
    bx, by, bz = base
    stipe_r = max(cap_r * 0.16, 0.00035)
    add_tube(parts, f"stipe_{prefix}", parent, (bx, by, bz), (bx, by + height, bz), stipe_r, stipe_color, "stipe", 0.58, 0.0)
    cap_t = max(cap_r * 0.22, 0.0008)
    add_box(
        parts,
        f"cap_{prefix}",
        f"stipe_{prefix}",
        bx - cap_r,
        bx + cap_r,
        by + height,
        by + height + cap_t,
        bz - cap_r,
        bz + cap_r,
        cap_color,
        "pileus",
        0.4,
        0.0,
    )
    for i in range(brims):
        yaw = 2.0 * math.pi * i / max(brims, 1)
        add_ray(
            parts,
            f"brim_{prefix}_{i}",
            f"cap_{prefix}",
            (bx, by + height, bz),
            cap_r * 1.05,
            yaw,
            -0.22,
            max(cap_r * 0.11, 0.0003),
            cap_color,
            "pileus_margin",
            0.42,
        )
    for i in range(gills):
        yaw = 2.0 * math.pi * (i + 0.5) / max(gills, 1)
        add_ray(
            parts,
            f"gill_{prefix}_{i}",
            f"cap_{prefix}",
            (bx, by + height - cap_t * 0.2, bz),
            cap_r * 0.92,
            yaw,
            -0.48,
            max(cap_r * 0.045, 0.00025),
            gill_color,
            "lamella",
            0.36,
        )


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


def sections_for(part) -> list:
    kind = part[2]
    if kind != "sections":
        raise RuntimeError(f"{part[0]} uses {kind}; 4-vertex slabs and raw tubes are removed")
    return part[3]


def _section_bounds(sections):
    xs = [p[0] for ring in sections for p in ring]
    ys = [p[1] for ring in sections for p in ring]
    zs = [p[2] for ring in sections for p in ring]
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


def part_bounds(part):
    return _section_bounds(sections_for(part))


def visual_low(part) -> float:
    return min(p[1] for ring in sections_for(part) for p in ring)


def true_bounds(model):
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    return mins, maxs


def model_aabb(model):
    mins, maxs = true_bounds(model)
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.0002), 5) for v in maxs]


def centroid(part):
    x0, x1, y0, y1, z0, z1 = part_bounds(part)
    return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)


def authored_triangles(parts) -> int:
    """Control-mesh triangles before cubic samples. Header count is at least this."""
    total = 0
    for part in parts:
        secs = sections_for(part)
        for left, right in zip(secs, secs[1:]):
            total += 2 * min(len(left), len(right))
        total += 2 * (len(secs[0]) - 2)
    return total


def bone_len(part):
    bounds = part_bounds(part)
    dx = bounds[1] - bounds[0]
    dy = bounds[3] - bounds[2]
    dz = bounds[5] - bounds[4]
    return max(0.0004, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def add_secs(parts, key, parent, sections, rgb, semantic, rough=0.52, metal=0.0):
    if len(sections) < 3:
        raise RuntimeError(f"{key} has {len(sections)} stations")
    arity = len(sections[0])
    if arity < 16 or arity > 24:
        raise RuntimeError(f"{key} ring arity {arity}")
    for ring in sections:
        if len(ring) != arity:
            raise RuntimeError(f"{key} mixed ring arity")
    parts.append((key, parent, "sections", sections, (float(rgb[0]), float(rgb[1]), float(rgb[2])), float(rough), float(metal), semantic))


def spine_loft(stations, kind="ellipse", k=16, frame="up", collar=0.20, **kw):
    return loft_sections(stations, k=k, kind=kind, frame=frame, collar_frac=collar, **kw)


def tube_along(pts, r0, r1, k=16, bulge=0.0, collar=0.20):
    spine = []
    last = max(1, len(pts) - 1)
    for i, p in enumerate(pts):
        u = i / last
        radius = max(0.00045, r0 * (1.0 - u) + r1 * u + bulge * math.sin(math.pi * u))
        spine.append((tuple(p), radius, max(0.00045, radius * 0.92)))
    return spine_loft(spine, k=k, collar=collar)


def arc_mesh(origin, az, length, r0, r1, steps=4, pitch0=0.8, droop=0.25, down=False, k=16, bulge=0.0):
    pts = grow_arc(origin, az, length, steps, pitch0=pitch0, droop=droop, down=down)
    return pts, tube_along(pts, r0, r1, k=k, bulge=bulge, collar=0.20)


def shaft(p0, p1, r0, r1, stations=5, k=16, bulge=0.0):
    spine = []
    for i in range(stations):
        t = i / (stations - 1)
        center = (
            p0[0] + (p1[0] - p0[0]) * t,
            p0[1] + (p1[1] - p0[1]) * t,
            p0[2] + (p1[2] - p0[2]) * t,
        )
        radius = max(0.00045, r0 * (1.0 - t) + r1 * t + bulge * math.sin(math.pi * t))
        spine.append((center, radius, radius * 0.94))
    return spine_loft(spine, k=k, collar=0.20)


def datum_collar(radius, height, k=18):
    return spine_loft([
        ((0.0, 0.0014, 0.0), radius * 0.78, radius * 0.74),
        ((0.0, height * 0.48, 0.0), radius, radius * 0.94),
        ((0.0, height * 0.86, 0.0), radius * 0.66, radius * 0.62),
        ((0.0, height, 0.0), radius * 0.42, radius * 0.4),
    ], k=k, collar=0.18)


def blade(origin, az, length, width, pitch0, droop, k=16, twist=0.2, style="broad", steps=4):
    pts = grow_arc(origin, az, length, steps, pitch0=pitch0, droop=droop)
    return oriented_blade_sections(
        pts, leaf_width(style, width), thick=max(0.0011, width * 0.07), twist_rad=twist, k=k,
    )


def radial_gill(origin, az, length, height, thick, k=16):
    direction = vnorm((math.cos(az), 0.05, math.sin(az)))
    spine = []
    for i in range(3):
        t = i / 2.0
        center = vadd(origin, vmul(direction, length * t))
        center = (center[0], origin[1] - height * (0.35 + 0.65 * t), center[2])
        half_h = height * (0.18 + 0.16 * math.sin(math.pi * t))
        spine.append((center, max(0.00035, half_h), max(0.0003, thick * (0.7 - 0.2 * t))))
    return loft_sections(spine, k=k, kind="ellipse", frame="up")


def _ring_center(ring):
    count = float(len(ring))
    return (
        sum(p[0] for p in ring) / count,
        sum(p[1] for p in ring) / count,
        sum(p[2] for p in ring) / count,
    )


def gill_under_cap(cap, az, thick):
    """Decurrent lamella on the local underside. Not a rod dropped to the ring floor."""
    rings = list(cap)
    if len(rings) > 3:
        rings = [rings[1], rings[len(rings) // 2], rings[-1]]
    spine = []
    half = max(0.0011, min(0.0055, thick))
    for ring in rings:
        cx, _cy, cz = _ring_center(ring)
        best = max(ring, key=lambda p: (p[0] - cx) * math.cos(az) + (p[2] - cz) * math.sin(az))
        gy = best[1] - 0.0035
        spine.append(((best[0], gy, best[2]), half, max(0.0011, half * 0.34)))
    while len(spine) < 3:
        spine.append(spine[-1])
    return loft_sections(spine, k=16, kind="ellipse", frame="up")


def serrated_obovate(origin, az, length, width):
    """Leathery obovate blade, wider toward the tip, with a toothed margin."""
    pts = grow_arc(origin, az, length, 2, pitch0=1.02, droop=0.34)
    def width_at(t, lw=width):
        body = math.sin(math.pi * (max(t, 0.0) ** 0.42))
        teeth = 0.58 + 0.42 * abs(math.sin(7.0 * math.pi * t))
        return max(0.0045, lw * body * teeth)
    return oriented_blade_sections(pts, width_at, thick=max(0.0015, width * 0.075), twist_rad=0.28, k=16)


def dome_cap(center, radius, height, k=20, stations=6, amp=0.07):
    spine = []
    for i in range(stations):
        t = i / (stations - 1)
        y = center[1] + height * math.cos(t * math.pi * 0.5)
        rad = max(radius * 0.08, radius * math.sin(t * math.pi * 0.5))
        spine.append(((center[0], y, center[2]), rad * (1.0 + amp * t * t), rad))
    return spine_loft(spine, kind="pileus", k=k, collar=0.16, waves=8, amplitude=amp)


def nodding_bell(attach, radius, k=20):
    x, y, z = attach
    spine = []
    stations = 7
    for i in range(stations):
        t = i / (stations - 1)
        yy = y - radius * (0.25 + 1.65 * t)
        rr = radius * (0.3 + 1.15 * math.sin(min(1.0, t) * math.pi * 0.84))
        spine.append(((x + radius * 0.05 * t, yy, z + radius * 0.45 * t), max(0.0012, rr), max(0.0011, rr * 0.8)))
    return spine_loft(spine, kind="corolla", k=k, collar=0.18, petals=5, amplitude=0.52)


def add_grounded_lignotuber(parts, radius, spread, color):
    """Woody crown and surface buttresses. Soles stay on y = 0. No hanging spikes."""
    add_secs(parts, "lignotuber_crown", "root_collar", spine_loft([
        ((0.0, 0.008, 0.0), radius * 1.15, radius * 1.05),
        ((0.0, 0.028, 0.0), radius * 1.45, radius * 1.28),
        ((0.0, 0.052, 0.0), radius * 1.05, radius * 0.92),
        ((0.0, 0.078, 0.0), radius * 0.62, radius * 0.55),
    ], k=18, collar=0.16), color, "lignotuber", 0.8)
    flares = (
        ("taproot", 0.35, spread * 0.72, radius * 0.55),
        ("lateral_root_e", 0.05, spread * 0.85, radius * 0.42),
        ("lateral_root_w", math.pi, spread * 0.80, radius * 0.40),
        ("lateral_root_n", math.pi / 2.0, spread * 0.62, radius * 0.36),
        ("lateral_root_s", -math.pi / 2.0, spread * 0.60, radius * 0.34),
        ("lateral_root_ne", 0.78, spread * 0.55, radius * 0.30),
        ("lateral_root_nw", -0.74, spread * 0.52, radius * 0.28),
    )
    for name, az, length, rad in flares:
        r0 = min(0.020, rad)
        r1 = r0 * 0.46
        pts = []
        steps = 4
        for i in range(steps):
            t = i / (steps - 1)
            y = 0.050 * (1.0 - t) + (r1 * 1.35 + 0.006) * t
            pts.append((math.cos(az) * length * t, y, math.sin(az) * length * t))
        add_secs(parts, name, "lignotuber_crown", tube_along(pts, r0, r1, k=16), color, "surface_buttress", 0.84)


def add_root_system(parts, depth, spread, rad, color):
    _pts, mesh = arc_mesh((0.0, -0.002, 0.008), 0.4, depth, rad * 1.2, rad * 0.26, steps=4, pitch0=0.18, droop=0.08, down=True, k=16, bulge=rad * 0.12)
    add_secs(parts, "taproot", "root_collar", mesh, color, "taproot", 0.86)
    named = (("e", 0.0), ("w", math.pi), ("n", math.pi / 2.0), ("s", -math.pi / 2.0), ("ne", 0.78), ("nw", -0.74))
    for name, az in named:
        origin = (math.cos(az) * rad * 0.8, -0.003, math.sin(az) * rad * 0.8)
        _pts, mesh = arc_mesh(origin, az, spread, rad * 0.7, rad * 0.16, steps=4, pitch0=1.2, droop=-0.16, down=True, k=16)
        add_secs(parts, f"lateral_root_{name}", "root_collar", mesh, color, "lateral_root", 0.84)


def add_mycelial_net(parts, spread, depth, color, tips=True):
    core_r = max(0.0032, spread * 0.1)
    add_secs(parts, "mycelium_core", None, spine_loft([
        ((0.0, 0.0013, 0.0), core_r * 0.82, core_r * 0.74),
        ((0.0, core_r * 0.9, 0.0), core_r * 1.3, core_r * 1.12),
        ((0.0, core_r * 1.6, 0.0), core_r * 0.9, core_r * 0.78),
        ((0.0, core_r * 2.0, 0.0), core_r * 0.42, core_r * 0.38),
    ], k=18, collar=0.18), color, "mycelium_core", 0.78)
    rad = max(0.001, core_r * 0.4)
    dirs = (
        ("e", 0.0), ("w", math.pi), ("n", math.pi / 2.0), ("s", -math.pi / 2.0),
        ("ne", 0.8), ("nw", -0.78), ("se", 2.36), ("sw", -2.4),
    )
    for name, az in dirs:
        origin = (math.cos(az) * rad, -0.002, math.sin(az) * rad)
        _pts, mesh = arc_mesh(origin, az, spread, rad, rad * 0.26, steps=4, pitch0=1.16, droop=-0.2, down=True, k=16, bulge=rad * 0.15)
        add_secs(parts, f"hypha_{name}", "mycelium_core", mesh, color, "mycelium_hypha", 0.74)
        if not tips:
            continue
        tip_origin = (math.cos(az) * spread * 0.58, -depth * 0.7, math.sin(az) * spread * 0.58)
        bend = az + (0.65 if name in ("e", "n", "ne", "se") else -0.65)
        _pts, tip = arc_mesh(tip_origin, bend, spread * 0.46, rad * 0.52, rad * 0.18, steps=3, pitch0=1.32, droop=-0.08, down=True, k=16)
        add_secs(parts, f"hypha_{name}_tip", f"hypha_{name}", tip, color, "mycelium_hypha", 0.74)
    core_r = max(0.0032, spread * 0.1)
    add_secs(parts, "hypha_cross_ew", "mycelium_core", tube_along([
        (core_r * 0.85, core_r * 0.7, 0.0),
        (0.0, -depth * 0.5, 0.0),
        (-spread * 0.38, -depth * 0.74, -0.012),
    ], rad * 0.46, rad * 0.2, k=16), color, "mycelium_anastomosis", 0.7)
    add_secs(parts, "hypha_cross_ns", "mycelium_core", tube_along([
        (0.0, core_r * 0.7, core_r * 0.85),
        (0.0, -depth * 0.5, 0.0),
        (-0.02, -depth * 0.7, -spread * 0.36),
    ], rad * 0.46, rad * 0.2, k=16), color, "mycelium_anastomosis", 0.7)


def build_bluebell():
    parts = []
    soil = (0.38, 0.24, 0.13)
    leaf_c = (0.14, 0.52, 0.2)
    stem_c = (0.18, 0.46, 0.18)
    blue = (0.18, 0.24, 0.88)
    pale = (0.9, 0.92, 0.98)
    throat_c = (0.62, 0.7, 0.98)
    add_secs(parts, "root_collar", None, datum_collar(0.014, 0.02, k=18), soil, "root_collar", 0.84)
    add_root_system(parts, 0.09, 0.08, 0.0042, soil)
    for i in range(8):
        az = 2.0 * math.pi * i / 8.0
        mesh = blade((0.0, 0.014, 0.0), az, 0.095, 0.02, 1.12, 0.28, k=16, twist=0.25, style="broad", steps=5)
        add_secs(parts, f"leaf_{i:02d}", "root_collar", mesh, leaf_c, "basal_leaf", 0.5)
    for i in range(6):
        az = 2.0 * math.pi * i / 6.0 + 0.35
        pts, ped = arc_mesh((0.0, 0.02, 0.0), az, 0.28, 0.0026, 0.0015, steps=5, pitch0=0.48, droop=0.16, k=16)
        add_secs(parts, f"pedicel_{i:02d}", "root_collar", ped, stem_c, "pedicel", 0.48)
        tip = pts[-1]
        add_secs(parts, f"bell_{i:02d}", f"pedicel_{i:02d}", nodding_bell(tip, 0.02, k=20), blue, "campanulate_corolla", 0.32)
        add_secs(parts, f"style_{i:02d}", f"bell_{i:02d}", shaft(tip, (tip[0], tip[1] - 0.024, tip[2] + 0.008), 0.0016, 0.0008, stations=4, k=16), pale, "style", 0.28)
        add_secs(parts, f"throat_{i:02d}", f"bell_{i:02d}", shaft((tip[0], tip[1] - 0.004, tip[2]), (tip[0], tip[1] - 0.016, tip[2] + 0.004), 0.0065, 0.0032, stations=4, k=16), throat_c, "corolla_throat", 0.3)
    return parts


def build_waratah():
    parts = []
    bark = (0.48, 0.28, 0.14)
    soil = (0.34, 0.2, 0.11)
    leaf_c = (0.08, 0.4, 0.14)
    red = (0.86, 0.05, 0.08)
    cream = (0.96, 0.84, 0.42)
    add_secs(parts, "root_collar", None, datum_collar(0.07, 0.09, k=18), bark, "root_collar", 0.82)
    add_grounded_lignotuber(parts, 0.16, 0.34, bark)
    trunk_a = (0.0, 0.09, 0.0)
    trunk_b = (0.02, 1.4, 0.02)
    add_secs(parts, "trunk", "root_collar", shaft(trunk_a, trunk_b, 0.05, 0.03, stations=8, k=18, bulge=0.008), bark, "woody_stem", 0.78)
    stems = (("a", 0.18, 2.42, 0.14), ("b", -0.24, 2.2, -0.08), ("c", 0.06, 1.95, -0.22))
    stem_a = (0.02, 1.2, 0.02)
    for name, x, y, z in stems:
        add_secs(parts, f"stem_{name}", "trunk", shaft(stem_a, (x, y, z), 0.022, 0.012, stations=6, k=16), bark, "woody_stem", 0.74)
    leaf_c = (0.05, 0.32, 0.09)
    leaf_i = 0
    for i in range(8):
        t = i / 7.0
        origin = tuple(trunk_a[k] + (trunk_b[k] - trunk_a[k]) * t for k in range(3))
        az = 2.0 * math.pi * i / 8.0
        mesh = serrated_obovate(origin, az, 0.34, 0.055)
        add_secs(parts, f"leaf_{leaf_i:02d}", "trunk", mesh, leaf_c, "foliar_spray", 0.62)
        leaf_i += 1
    for name, x, y, z in stems:
        tip = (x, y, z)
        for s in range(5):
            t = 0.2 + 0.8 * (s / 4.0)
            origin = tuple(stem_a[k] + (tip[k] - stem_a[k]) * t for k in range(3))
            az = 0.4 + s * 1.15 + (0.3 if name == "b" else 0.0)
            mesh = serrated_obovate(origin, az, 0.22, 0.042)
            add_secs(parts, f"leaf_{leaf_i:02d}", f"stem_{name}", mesh, leaf_c, "foliar_spray", 0.62)
            leaf_i += 1
    for head, (name, x, y, z) in enumerate(stems[:2]):
        add_secs(parts, f"cone_{head}", f"stem_{name}", shaft((x, y, z), (x, y + 0.09, z), 0.022, 0.03, stations=4, k=16, bulge=0.01), (0.62, 0.07, 0.1), "inflorescence_cone", 0.58)
        for i in range(6):
            az = 2.0 * math.pi * i / 6.0 + head * 0.2
            pitch = 0.48 + (i % 4) * 0.3
            mesh = blade((x, y + 0.02, z), az, 0.17, 0.034, pitch, 0.12, k=16, twist=0.08, style="broad", steps=3)
            add_secs(parts, f"bract_{head}_{i:02d}", f"cone_{head}", mesh, red, "involucral_bract", 0.38)
        for i in range(4):
            az = i * 2.399963
            pitch = 0.28 + (i % 4) * 0.2
            _pts, mesh = arc_mesh((x, y + 0.035, z), az, 0.075, 0.0065, 0.0024, steps=3, pitch0=pitch, droop=0.06, k=16)
            add_secs(parts, f"floret_{head}_{i:02d}", f"cone_{head}", mesh, red, "tubular_floret", 0.34)
        for i in range(2):
            az = i * 1.05 + 0.2
            _pts, mesh = arc_mesh((x, y + 0.05, z), az, 0.04, 0.0024, 0.0013, steps=3, pitch0=0.36, droop=0.02, k=16)
            add_secs(parts, f"style_{head}_{i}", f"cone_{head}", mesh, cream, "floral_style", 0.3)
    return parts


def build_desert_pea():
    parts = []
    soil = (0.42, 0.28, 0.15)
    runner_c = (0.4, 0.5, 0.3)
    foliage = (0.3, 0.58, 0.28)
    red = (0.9, 0.04, 0.06)
    black = (0.035, 0.03, 0.028)
    add_secs(parts, "root_collar", None, datum_collar(0.02, 0.024, k=18), soil, "root_collar", 0.8)
    add_root_system(parts, 0.12, 0.3, 0.006, soil)
    runners = (
        ("runner_z", math.pi / 2.0, 0.52),
        ("runner_zb", -math.pi / 2.0, 0.44),
        ("runner_x", 0.0, 0.48),
        ("runner_xb", math.pi, 0.46),
    )
    runner_pts = {}
    for key, az, length in runners:
        pts, mesh = arc_mesh((0.0, 0.016, 0.0), az, length, 0.0075, 0.0034, steps=5, pitch0=1.48, droop=0.06, k=16)
        runner_pts[key] = pts
        add_secs(parts, key, "root_collar", mesh, runner_c, "prostrate_runner", 0.62)
    runner_keys = [key for key, _az, _length in runners]
    for i in range(8):
        parent = runner_keys[i % len(runner_keys)]
        pts = runner_pts[parent]
        origin = pts[min(len(pts) - 1, 1 + (i % 3))]
        mesh = blade(origin, 0.4 + i * 0.7, 0.07, 0.018, 0.95, 0.22, k=16, twist=0.3, style="pinnate", steps=4)
        add_secs(parts, f"leaflet_{i:02d}", parent, mesh, foliage, "pinnate_leaflet", 0.5)
    flowers = []
    for key, _az, _length in runners:
        pts = runner_pts[key]
        flowers.append((pts[min(2, len(pts) - 1)], key))
        if key == "runner_z":
            flowers.append((pts[-1], key))
    for i, (origin, parent) in enumerate(flowers):
        x, y, z = origin
        banner = blade((x, y, z), 0.15, 0.15, 0.048, 0.32, 0.04, k=20, twist=0.05, style="broad", steps=5)
        add_secs(parts, f"banner_{i:02d}", parent, banner, red, "pea_banner", 0.34)
        add_secs(parts, f"boss_{i:02d}", f"banner_{i:02d}", shaft((x, y + 0.045, z + 0.008), (x, y + 0.09, z + 0.016), 0.016, 0.011, stations=5, k=16, bulge=0.006), black, "pea_boss", 0.18, 0.14)
        for side, name in ((-1, "l"), (1, "r")):
            wing = blade((x + side * 0.008, y + 0.03, z + 0.008), side * 0.8, 0.06, 0.018, 0.7, 0.15, k=16, twist=side * 0.4, style="broad", steps=4)
            add_secs(parts, f"wing_{i:02d}_{name}", f"banner_{i:02d}", wing, red, "pea_wing", 0.36)
        keel = blade((x, y + 0.02, z + 0.01), 0.05, 0.05, 0.016, 1.15, 0.35, k=16, twist=0.1, style="broad", steps=4)
        add_secs(parts, f"keel_{i:02d}", f"banner_{i:02d}", keel, (0.72, 0.05, 0.08), "pea_keel", 0.36)
    return parts


def build_nuytsia():
    parts = []
    bark = (0.76, 0.72, 0.64)
    soil = (0.36, 0.22, 0.12)
    leaf_c = (0.14, 0.46, 0.16)
    gold = (0.98, 0.52, 0.05)
    ember = (0.9, 0.3, 0.04)
    add_secs(parts, "root_collar", None, datum_collar(0.28, 0.24, k=20), bark, "root_collar", 0.8)
    add_root_system(parts, 1.45, 2.3, 0.06, soil)
    for i in range(4):
        az = 0.5 + i * 1.45
        _pts, mesh = arc_mesh((math.cos(az) * 0.08, -0.02, math.sin(az) * 0.08), az, 1.1, 0.03, 0.008, steps=4, pitch0=1.05, droop=-0.25, down=True, k=16)
        add_secs(parts, f"haustorium_{i:02d}", "taproot", mesh, soil, "haustorial_root", 0.84)
    add_secs(parts, "trunk_00", "root_collar", shaft((0.0, 0.24, 0.0), (0.04, 2.5, 0.03), 0.26, 0.16, stations=6, k=20, bulge=0.02), bark, "trunk", 0.76)
    add_secs(parts, "trunk_01", "trunk_00", shaft((0.04, 2.5, 0.03), (0.02, 4.7, -0.02), 0.16, 0.1, stations=5, k=18), bark, "trunk", 0.74)
    add_secs(parts, "trunk_02", "trunk_01", shaft((0.02, 4.7, -0.02), (-0.02, 6.35, 0.04), 0.1, 0.06, stations=5, k=18), bark, "trunk", 0.72)
    add_secs(parts, "trunk_03", "trunk_02", shaft((-0.02, 6.35, 0.04), (0.0, 7.35, 0.0), 0.06, 0.035, stations=4, k=16), bark, "trunk", 0.7)
    for i in range(4):
        az = 2.0 * math.pi * i / 4.0 + 0.2
        oy = (4.7, 5.525, 5.9375, 6.35)[i]
        parent = "trunk_02"
        span = (oy - 4.7) / (6.35 - 4.7)
        origin = (0.02 + (-0.02 - 0.02) * span, oy, -0.02 + (0.04 - -0.02) * span)
        pts, mesh = arc_mesh(origin, az, 1.75, 0.038, 0.016, steps=4, pitch0=0.82, droop=0.28, k=16)
        add_secs(parts, f"bough_{i:02d}", parent, mesh, bark, "scaffold_bough", 0.7)
        tip = pts[-1]
        for k in range(8):
            color = gold if (i + k) % 2 == 0 else ember
            if k >= 3:
                continue
            _pts, flower = arc_mesh(tip, az + k * 0.9, 0.32, 0.012, 0.004, steps=3, pitch0=0.55 + (k % 3) * 0.25, droop=0.12, k=16)
            add_secs(parts, f"blossom_{i}_{k}", f"bough_{i:02d}", flower, color, "christmas_blossom", 0.36)
        for k in range(2):
            mesh = blade(tip, az + k * 1.4, 0.28, 0.04, 1.15, 0.4, k=16, twist=0.8, style="falcate", steps=4)
            add_secs(parts, f"leafspray_{i}_{k}", f"bough_{i:02d}", mesh, leaf_c, "foliar_spray", 0.48)
    return parts


def build_gymea():
    parts = []
    soil = (0.38, 0.24, 0.13)
    leaf_c = (0.1, 0.42, 0.14)
    scape_c = (0.55, 0.62, 0.26)
    red = (0.84, 0.06, 0.09)
    cream = (0.95, 0.78, 0.28)
    add_secs(parts, "root_collar", None, datum_collar(0.1, 0.1, k=18), soil, "root_collar", 0.82)
    add_root_system(parts, 0.6, 0.9, 0.022, soil)
    for i in range(36):
        az = 2.0 * math.pi * i / 36.0
        outer = i % 2 == 0
        mesh = blade((0.0, 0.06, 0.0), az, 1.6 if outer else 1.28, 0.055, 0.98 if outer else 1.18, 0.62, k=16, twist=0.15, style="broad", steps=3)
        add_secs(parts, f"strap_{i:02d}", "root_collar", mesh, leaf_c, "strap_leaf", 0.5)
    add_secs(parts, "scape_00", "root_collar", shaft((0.0, 0.08, 0.0), (0.0, 1.55, 0.0), 0.032, 0.024, stations=5, k=16), scape_c, "floral_scape", 0.58)
    add_secs(parts, "scape_01", "scape_00", shaft((0.0, 1.55, 0.0), (0.0, 2.85, 0.0), 0.024, 0.016, stations=5, k=16), scape_c, "floral_scape", 0.56)
    add_secs(parts, "scape_02", "scape_01", shaft((0.0, 2.85, 0.0), (0.0, 4.02, 0.0), 0.016, 0.011, stations=5, k=16), scape_c, "floral_scape", 0.54)
    add_secs(parts, "head_core", "scape_02", shaft((0.0, 4.02, 0.0), (0.0, 4.2, 0.0), 0.04, 0.028, stations=4, k=18, bulge=0.012), red, "inflorescence_core", 0.4)
    for i in range(6):
        az = i * 2.399963
        pitch = 0.25 + (i % 6) * 0.18
        _pts, mesh = arc_mesh((0.0, 4.05, 0.0), az, 0.26, 0.014, 0.004, steps=3, pitch0=pitch, droop=0.08, k=16)
        add_secs(parts, f"floret_{i:02d}", "head_core", mesh, red, "gymea_floret", 0.36)
    for i in range(3):
        az = i * 1.2
        _pts, mesh = arc_mesh((0.0, 4.12, 0.0), az, 0.08, 0.004, 0.002, steps=3, pitch0=0.4, droop=0.05, k=16)
        add_secs(parts, f"anther_{i:02d}", "head_core", mesh, cream, "anther", 0.32)
    return parts


def build_greenhood():
    parts = []
    soil = (0.4, 0.26, 0.15)
    leaf_c = (0.16, 0.52, 0.22)
    stem_c = (0.3, 0.55, 0.24)
    hood_c = (0.34, 0.74, 0.32)
    white = (0.93, 0.96, 0.9)
    lip = (0.78, 0.14, 0.07)
    add_secs(parts, "root_collar", None, datum_collar(0.01, 0.014, k=16), soil, "root_collar", 0.82)
    add_root_system(parts, 0.07, 0.055, 0.003, soil)
    for i in range(8):
        az = 2.0 * math.pi * i / 8.0 + 0.3
        mesh = blade((0.0, 0.012, 0.0), az, 0.07, 0.018, 1.05, 0.3, k=20, twist=0.2, style="broad", steps=5)
        add_secs(parts, f"leaf_{i:02d}", "root_collar", mesh, leaf_c, "basal_leaf", 0.5)
    add_secs(parts, "scape", "root_collar", shaft((0.0, 0.012, 0.0), (0.0, 0.17, 0.0), 0.0034, 0.0024, stations=5, k=16), stem_c, "scape", 0.5)
    hood_back = [
        ((0.0, 0.168, 0.0), 0.012, 0.01),
        ((0.0, 0.205, 0.012), 0.018, 0.012),
        ((0.0, 0.238, 0.02), 0.022, 0.014),
        ((0.0, 0.252, 0.04), 0.02, 0.013),
    ]
    add_secs(parts, "hood_back", "scape", spine_loft(hood_back, k=22, collar=0.2), hood_c, "dorsal_hood", 0.36)
    hood_front = [
        ((0.0, 0.25, 0.038), 0.02, 0.013),
        ((0.0, 0.228, 0.062), 0.022, 0.012),
        ((0.0, 0.19, 0.082), 0.02, 0.01),
        ((0.0, 0.15, 0.078), 0.014, 0.008),
        ((0.0, 0.125, 0.055), 0.008, 0.005),
    ]
    add_secs(parts, "hood_front", "hood_back", spine_loft(hood_front, kind="scallop", k=22, collar=0.18, lobes=7, amplitude=0.12), hood_c, "nodding_hood", 0.34)
    lining = [
        ((0.0, 0.242, 0.04), 0.012, 0.008),
        ((0.0, 0.21, 0.06), 0.014, 0.008),
        ((0.0, 0.17, 0.07), 0.01, 0.006),
        ((0.0, 0.145, 0.055), 0.006, 0.004),
    ]
    add_secs(parts, "hood_lining", "hood_front", spine_loft(lining, k=18, collar=0.16), white, "hood_lining", 0.3)
    for i in range(8):
        az = -0.7 + 1.4 * i / 7.0
        mesh = blade((0.0, 0.205, 0.012), az, 0.055, 0.008, 0.7 + i * 0.04, 0.45, k=16, twist=0.1, style="broad", steps=4)
        add_secs(parts, f"gore_{i:02d}", "hood_back", mesh, hood_c, "hood_gore", 0.38)
    for i in range(6):
        az = -0.35 + 0.7 * i / 5.0
        _pts, vein = arc_mesh((0.0, 0.19, 0.075), az, 0.04, 0.0016, 0.0007, steps=3, pitch0=0.7, droop=0.28, k=16)
        add_secs(parts, f"vein_{i:02d}", "hood_front", vein, white, "hood_vein", 0.28)
    for side, name in ((-1, "l"), (1, "r")):
        _pts, petal = arc_mesh((side * 0.004, 0.185, 0.02), side * 0.9, 0.04, 0.0032, 0.0012, steps=3, pitch0=1.05, droop=0.2, k=16)
        add_secs(parts, f"lateral_petal_{name}", "hood_back", petal, hood_c, "lateral_petal", 0.4)
    labellum = blade((0.0, 0.15, 0.078), 0.02, 0.055, 0.01, 1.2, 0.4, k=20, twist=0.05, style="broad", steps=5)
    add_secs(parts, "labellum", "hood_front", labellum, lip, "irritable_labellum", 0.32)
    return parts


def build_ghost():
    """Pleurotoid rosette on a grounded stump. Gills stay under the caps."""
    parts = []
    wood = (0.12, 0.07, 0.05)
    umber = (0.42, 0.26, 0.12)
    cap_c = (0.88, 0.80, 0.60)
    gill_c = (0.68, 0.94, 0.74)
    stipe_c = (0.94, 0.90, 0.78)
    stump = loft_sections([
        ((0.0, 0.038, -0.11), 0.036, 0.042),
        ((0.0, 0.040, -0.04), 0.038, 0.050),
        ((0.0, 0.039, 0.04), 0.037, 0.048),
        ((0.0, 0.036, 0.11), 0.034, 0.040),
    ], k=20, kind="superellipse", frame="lateral", collar_frac=None, exponent=2.5)
    add_secs(parts, "eucalypt_wood_base", None, stump, wood, "eucalypt_wood_base", 0.86)
    for name, az, length in (("stump_flare_e", 0.15, 0.09), ("stump_flare_w", math.pi - 0.1, 0.085)):
        pts = []
        for i in range(4):
            t = i / 3.0
            pts.append((
                math.cos(az) * (0.03 + length * t),
                max(0.006, 0.030 - 0.018 * t),
                math.sin(az) * (0.02 + length * 0.35 * t),
            ))
        add_secs(parts, name, "eucalypt_wood_base", tube_along(pts, 0.016, 0.008, k=16), wood, "stump_flare", 0.84)
    bodies = (
        ("00", 0.050, 0.100, 0.35),
        ("01", 0.038, 0.086, 1.45),
        ("02", 0.044, 0.078, 2.55),
        ("03", 0.032, 0.070, 3.70),
        ("04", 0.036, 0.064, 4.85),
    )
    for prefix, rise, cap_r, az in bodies:
        root = (math.cos(az) * 0.026, 0.062, math.sin(az) * 0.018)
        tip = (
            root[0] + math.cos(az) * cap_r * 0.22,
            root[1] + rise + 0.02,
            root[2] + math.sin(az) * cap_r * 0.22,
        )
        mid = (
            root[0] * 0.45 + tip[0] * 0.55,
            root[1] + (tip[1] - root[1]) * 0.55,
            root[2] * 0.45 + tip[2] * 0.55,
        )
        mesh = tube_along([root, mid, tip], cap_r * 0.16, cap_r * 0.08, k=16)
        add_secs(parts, f"stipe_{prefix}", "eucalypt_wood_base", mesh, stipe_c, "stipe", 0.55)
        # Pileus grows along -axis: outward from the stump and drooping, so the gilled face is underneath.
        axis = (-math.cos(az), 0.22, -math.sin(az))
        cap = pileus_funnel_sections(
            tip, axis,
            height=cap_r * 1.05, r_inner=cap_r * 0.16, r_outer=cap_r * 0.92,
            k=20, waves=7, wave_amp=0.07, stations=5,
        )
        add_secs(parts, f"cap_{prefix}", f"stipe_{prefix}", cap, cap_c, "pileus", 0.42)
        centre = loft_sections([
            (tip, cap_r * 0.10, cap_r * 0.06),
            ((tip[0] + math.cos(az) * cap_r * 0.04, tip[1] + 0.003, tip[2] + math.sin(az) * cap_r * 0.04), cap_r * 0.14, cap_r * 0.08),
            ((tip[0] + math.cos(az) * cap_r * 0.08, tip[1] + 0.005, tip[2] + math.sin(az) * cap_r * 0.08), cap_r * 0.06, cap_r * 0.04),
        ], k=16, kind="ellipse", frame="up", collar_frac=0.16)
        add_secs(parts, f"centre_{prefix}", f"cap_{prefix}", centre, umber, "pileus_centre", 0.5)
        n_gills = 12 if prefix == "00" else 9
        thick = max(0.0032, cap_r * 0.055)
        for i in range(n_gills):
            ang = az + (-1.05 + 2.10 * i / max(1, n_gills - 1))
            gill = gill_under_cap(cap, ang, thick)
            add_secs(parts, f"gill_{prefix}_{i}", f"cap_{prefix}", gill, gill_c, "lamella", 0.32)
    _seat_on_host(parts, "eucalypt_wood_base", goal=0.006)
    return parts


def _seat_on_host(parts, host_name, goal=0.006):
    """Shift a child's first ring onto the host cloud without moving the distal tip."""
    host = next(part for part in parts if part[0] == host_name)
    host_pts = [tuple(point) for ring in host[3] for point in ring]
    for part in parts:
        if part[1] != host_name:
            continue
        sections = part[3]
        for _ in range(8):
            best = None
            for ring in sections[:2]:
                for point in ring:
                    for host_point in host_pts:
                        dist2 = (point[0] - host_point[0]) ** 2 + (point[1] - host_point[1]) ** 2 + (point[2] - host_point[2]) ** 2
                        if best is None or dist2 < best[0]:
                            best = (dist2, point, host_point)
            dist = best[0] ** 0.5
            if dist <= goal:
                break
            scale = 1.0 - goal / dist
            src, dst = best[1], best[2]
            shift = [(dst[i] - src[i]) * scale for i in range(3)]
            for point in sections[0]:
                for axis in range(3):
                    point[axis] += shift[axis]


def build_pixie():
    parts = []
    web = (0.5, 0.36, 0.22)
    cap_c = (0.02, 0.75, 0.97)
    dimple_c = (0.04, 0.08, 0.5)
    stipe_c = (0.97, 0.98, 0.99)
    gill_c = (0.82, 0.96, 1.0)
    disc_c = (0.0, 0.5, 0.74)
    add_mycelial_net(parts, 0.048, 0.016, web, tips=False)
    spots = (
        ("00", (0.0, 0.0, 0.0), 0.03, 0.011, 0.4),
        ("01", (0.02, 0.0, 0.008), 0.024, 0.0085, 1.2),
        ("02", (-0.016, 0.0, 0.012), 0.026, 0.009, 2.4),
        ("03", (0.006, 0.0, -0.018), 0.022, 0.0075, -0.5),
        ("04", (-0.01, 0.0, -0.014), 0.025, 0.008, 3.3),
        ("05", (0.018, 0.0, -0.01), 0.02, 0.007, 0.9),
    )
    core_r = max(0.0032, 0.048 * 0.1)
    for prefix, (bx, _by, bz), height, radius, az in spots:
        root = (math.cos(az) * core_r * 0.85, core_r * 0.55, math.sin(az) * core_r * 0.85)
        tip = (bx, max(height, root[1] + radius), bz)
        mid = (
            root[0] * 0.4 + tip[0] * 0.6,
            (root[1] + tip[1]) * 0.5,
            root[2] * 0.4 + tip[2] * 0.6,
        )
        mesh = tube_along([root, mid, tip], radius * 0.2, radius * 0.08, k=16)
        add_secs(parts, f"stipe_{prefix}", "mycelium_core", mesh, stipe_c, "stipe", 0.42)
        cap = dome_cap((tip[0], tip[1] + radius * 0.02, tip[2]), radius * 1.25, radius * 2.2, k=16, stations=4, amp=0.12)
        add_secs(parts, f"cap_{prefix}", f"stipe_{prefix}", cap, cap_c, "pileus", 0.34)
        apex_y = tip[1] + radius * 0.02 + radius * 1.9
        add_secs(parts, f"dimple_{prefix}", f"cap_{prefix}", shaft((tip[0], apex_y, tip[2]), (tip[0], apex_y - radius * 0.22, tip[2]), max(0.0005, radius * 0.07), max(0.0006, radius * 0.14), stations=3, k=16, bulge=radius * 0.03), dimple_c, "cap_dimple", 0.3)
        n_gills = 28 if prefix == "00" else 3
        thick = max(0.00035, radius * 0.05)
        for i in range(n_gills):
            ang = 2.0 * math.pi * i / n_gills
            gill = gill_under_cap(cap, ang, thick)
            add_secs(parts, f"gill_{prefix}_{i}", f"cap_{prefix}", gill, gill_c, "lamella", 0.3)
    return parts


BUILDERS = {
    "wahlenbergia-gloriosa": build_bluebell,
    "telopea-speciosissima": build_waratah,
    "swainsona-formosa": build_desert_pea,
    "nuytsia-floribunda": build_nuytsia,
    "doryanthes-excelsa": build_gymea,
    "pterostylis-nutans": build_greenhood,
    "omphalotus-nidiformis": build_ghost,
    "mycena-interrupta": build_pixie,
}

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
    floor = min(visual_low(part) for part in parts)
    grounded = spec["slug"] in {"telopea-speciosissima", "omphalotus-nidiformis"}
    if grounded:
        if floor < -0.01:
            raise RuntimeError(f"{spec['slug']} dips below the ground datum y={floor}")
    elif floor >= -0.002:
        raise RuntimeError(f"{spec['slug']} missing subterranean extent y={floor}")
    if spec["slug"] == "omphalotus-nidiformis":
        datum_name = "eucalypt_wood_base"
    elif spec["slug"] == "telopea-speciosissima":
        datum_name = "root_collar"
    else:
        datum_name = "mycelium_core" if spec["kingdom"] == "Fungi" else "root_collar"
    datum = next(part for part in parts if part[0] == datum_name)
    y0 = visual_low(datum)
    if y0 > 0.004 or y0 < -0.001:
        raise RuntimeError(f"{spec['slug']} datum y={y0}")
    missing = [name for name in spec["required"] if name not in index]
    if missing:
        raise RuntimeError(f"{spec['slug']} missing {missing}")


def swing_for(key):
    if "labellum" in key:
        return 1.35
    if any(token in key for token in ("leaf", "bract", "strap", "banner", "bell", "floret", "blossom", "hood", "leaflet", "throat", "style", "wing", "keel")):
        return 0.62
    if key.startswith(("hypha", "lateral", "taproot")) or "mycelium" in key:
        return 0.22
    if "gill" in key or "cap" in key or "brim" in key:
        return 0.4
    if "pedicel" in key or "scape" in key or "stem" in key or "bough" in key:
        return 0.35
    return 0.28


def reference_height(spec, trait) -> float:
    dims = trait["dimensions_si"]
    for key in ("scape_height_m", "adult_height_m", "fruiting_height_m", "primary_extent_m"):
        if key in dims:
            return float(dims[key])
    return float(dims["primary_extent_m"])


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    parts = BUILDERS[spec["slug"]]()
    validate_parts(spec, parts)
    tris = authored_triangles(parts)
    if tris < 5800:
        raise RuntimeError(f"{spec['slug']} control triangles {tris} are below 5800")
    names = trait["identifiers"]["ala_namematching"]
    index = {part[0]: i for i, part in enumerate(parts)}
    mass = float(spec["mass"])
    share = max(mass / max(len(parts), 1), 1e-6)
    joints = []
    for part in parts:
        key = part[0]
        parent = part[1]
        joints.append((key, None if parent is None else index[parent], swing_for(key), bone_len(part), share))
    # Native skin binding admits at most 128 SKL2 joints. Extra plates stay in the
    # merged mesh and follow the nearest authored joint.
    if len(joints) > 120:
        joints = joints[:120]
    left_name, right_name = spec["contacts"]
    foot_l = centroid(next(part for part in parts if part[0] == left_name))
    foot_r = centroid(next(part for part in parts if part[0] == right_name))
    return {
        "slug": spec["slug"],
        "title": spec["title"],
        "scientific": trait["scientific_name"],
        "vernacular": trait["vernacular_en"] or spec["title"],
        "family": names.get("family") or "",
        "order": names.get("order") or "",
        "kingdom": spec["kingdom"],
        "blurb": spec["blurb"],
        "parts": parts,
        "joints": joints,
        "mass": mass,
        "height_m": reference_height(spec, trait),
        "tint": spec["tint"],
        "seed": 27000 + sum(ord(ch) for ch in spec["slug"]),
        "plan": spec["plan"],
        "hz": spec["hz"],
        "lat": spec["lat"],
        "lon": spec["lon"],
        "elev": spec["elev"],
        "clips": spec["clips"],
        "triggers": spec["triggers"],
        "morphs": spec["morphs"],
        "foot_l": foot_l,
        "foot_r": foot_r,
        "wavelength_nm": spec["wavelength_nm"],
        "anchor": parts[0][0],
        "authored_triangles": tris,
        "anthocyanin": spec["anthocyanin"],
        "glow": spec["glow"],
        "root": parts[0][0],
    }


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def vibe_title(text: str) -> str:
    return text.replace('"', "").replace("'", "")


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    tmin, tmax = true_bounds(model)
    span_x = max(0.02, tmax[0] - tmin[0])
    span_y = max(0.02, tmax[1] - tmin[1])
    span_z = max(0.02, tmax[2] - tmin[2])
    length = max(0.02, aabb_max[2] - aabb_min[2])
    width = max(0.02, aabb_max[0] - aabb_min[0])
    height = max(0.02, tmax[1] - min(0.0, tmin[1]))
    lines = [
        f"// {vibe_title(model['title'])}",
        f"// TW-27 biosphere {model['plan']}. Basal datum y=0. Subterranean roots or mycelium y<0. +Y up, +Z forward.",
        "// Articulated loft: separate collar, root or hypha, stem, and floral or pileus parts, each with at least three rings.",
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
        key, parent, _kind, _geom, rgb, rough, metal, _semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:m_{key},semantic_id:"ecopunk:OrganismPart#{key}",'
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
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.0016,",
        "    bands: [6, 3], band_strength: 0.32, roughness: 0.46, metallic: 0.000000",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        "base_color: [1.000000,1.000000,1.000000],",
        "    roughness: 0.460000, metallic: 0.000000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
        "});",
        "// Assembly container keeps per-part color. UV01 is grafted from the unwrap compile.",
        "let pbr_base = assembly.container_10d;",
        'let pbr_compiled = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        "    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,",
        "    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,",
        f'    albedo: surface_maps.colour, entity_iri: "{entity}#maps", topology: true, spatial_index: true',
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
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:210"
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
            f'iri:"{entity}#{name}",world_position_m:[{n(cx)},{n(cy)},{n(cz)}],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    falloff = max(0.0012, min(height * 0.08, 0.45))
    root = model["root"]
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{root}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.00012, min(height * 0.01, 0.04))
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index % 2 == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[{n(delta * 0.25)},{n(sign * delta * 0.4)},{n(delta * 0.2)}]}}]"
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
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(spring)}, rest_height_m: {n(max(0.01, min(height * 0.2, 1.2)))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.0002, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_alert = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(spring)}, rest_height_m: {n(max(0.01, min(height * 0.2, 1.2)))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.0003, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{model["anchor"]}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#FloraOrFungusAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    mass_lo = max(model["mass"] * 0.05, 0.00005)
    mass_hi = max(model["mass"] * 4.0, 0.2)
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [{n(span_z * 0.05)}, {n(span_z * 2.4)}],",
        f"        width_m: [{n(span_x * 0.05)}, {n(span_x * 2.4)}],",
        f"        height_m: [{n(0.002)}, {n(span_y * 2.2)}],",
        f"        mass_kg: [{n(mass_lo)}, {n(mass_hi)}]",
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
        "        { age_days: 2.0, stage: 0, crown_scale: 0.15, trunk_scale: 0.2, lai_multiplier: 0.05 },",
        "        { age_days: 40.0, stage: 1, crown_scale: 0.55, trunk_scale: 0.5, lai_multiplier: 0.4 },",
        "        { age_days: 200.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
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
        f'        graph_iri: "{entity}#socket_root_or_mycelium_socket_pollinator_or_substrate_socket_inflorescence_or_cap_socket_inspect",',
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
            f"{n(0.02 + index * 0.006)},0.0],transition:\"sine\""
            "}"
        )
    scale = max(height, 0.04)
    fl = model["foot_l"]
    blend_points = []
    corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
    for (x_pos, y_pos), clip in zip(corners, model["clips"]):
        blend_points.append(f'{{ x: {n(x_pos)}, y: {n(y_pos)}, clip_id: "{clip}" }}')
    upper = max(0.002, min(abs(fl[1]) + 0.02, scale * 0.25))
    lower = max(0.002, upper * 0.85)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, 0.0, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.008, min(scale * 0.05, 0.2)))}, inv_mass: 0.0 }},',
        f'        {{ id: "crown", position: [0.0, {n(max(0.01, tmax[1] * 0.7))}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.006, min(width * 0.15, 0.4)))}, inv_mass: {n(1.0 / max(model["mass"], 0.002))} }}',
        "    ],",
        "    area_override: { bounds_min: [-8.0, -4.0, -8.0], bounds_max: [8.0, 12.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.45, wind: [0.35, 0.0, 0.08] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.5",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.6, value: [0.0, {n(min(0.15, scale * 0.02))}, 0.0] }},",
        "        { time: 1.6, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.6, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, 0.0, 0.0], target: [{n(fl[0])}, {n(fl[1])}, {n(fl[2])}], pole: [0.0, {n(max(0.02, height * 0.2))}, 0.04],",
        f"    upper_length: {n(upper)}, lower_length: {n(lower)}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0004, 0.001], curr_rotation: [0.0, 0.015, 0.0, 0.9999], alpha: 0.5, teleport: false",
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
        "    source_10d: pbr_compiled, impostor_grid: 4, impostor_view_resolution: 16, aa_samples: 1",
        "});",
        'let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.12, falloff: "gaussian" }]',
        "});",
    ]
    if model["kingdom"] == "Fungi":
        lines.append(
            'let mycelium_net = capability.invoke("qualia.biosphere.grow_mycelium_anastomosis_and_bioluminescence", {'
            f' guild: "white_rot", steps: 8, step_length_m: {n(max(0.004, span_x * 0.08))},'
            f" influence_radius_m: {n(max(0.01, span_x * 0.2))}, anastomosis_radius_m: {n(max(0.002, span_x * 0.04))},"
            f" ambient_lux_factor: {n(0.05 if model['glow'] > 0.5 else 0.4)}, bioluminescence_intensity: {n(model['glow'])},"
            " substrate_moisture: 0.700000, temperature_c: 14.000000, colonization_years: 2"
            "});"
        )
        ecology_ref = "mycelium_net"
    else:
        lines += [
            'let prospect = capability.invoke("hypermedia.electromagnetics.synthesize_prospect_leaf_emf", {',
            f"    chlorophyll_ug_cm2: 36.000000, carotenoid_ug_cm2: 8.000000, anthocyanin_ug_cm2: {n(model['anthocyanin'])},",
            "    water_ewt_g_cm2: 0.015000, dry_matter_lma_g_cm2: 0.008000, mesophyll_n: 1.500000,",
            "    cuticle_ior: 1.450000, cuticle_roughness: 0.300000",
            "});",
        ]
        ecology_ref = "prospect"
    lines += [
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(tmin[0])}, {n(min(0.0, tmin[1]))}, {n(tmin[2])}], voxel_size: {n(max(0.008, min(scale * 0.15, 0.4)))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(max(0.01, tmax[1] * 0.72))}, 0.0], e_amplitude: [2.2, 3.4, 1.6],",
        f"        wavelength_nm: {n(model['wavelength_nm'])}, phase: 0.04, stokes: [0.08, 0.02, 0.01]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 12.0, mu_r: 1.0, conductivity_s_per_m: 0.08, model: "botanical_or_fungal_tissue", label: "{slug} field" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.9 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 3600, amplitude: 0.1 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 2400, amplitude: 0.05 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(model["hz"][0])
        + ", q: 1.2, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.02, fade_out_seconds: 0.08 },",
        "        { audio: tone_high, gain: 0.25, offset_seconds: 0.05, fade_in_seconds: 0.0, fade_out_seconds: 0.06 }",
        "    ],",
        "    master_gain: 0.4",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        f"let _chain_used = [ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti, impo_bake, spectral_slice, pbr_compiled, unwrapped, mikkt, bsdf, {ecology_ref}];",
        "let mut asset = { files: [",
        f'    {{ key: "{slug}.10d", resource: assembly.container_10d }},',
        f'    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},',
        '    { key: "_uv-carrier.10d", resource: pbr_compiled },',
        '    { key: "lods/lod0.10d", resource: skinned.container_10d },',
        '    { key: "lods/lod1.10d", resource: lod1_10d },',
        '    { key: "lods/lod2.10d", resource: lod2_10d },',
        '    { key: "lods/impostor.10d", resource: impostor.asset },',
        f'    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{slug}-substrate.m64", resource: substrate_m64 }},',
        f'    {{ key: "{slug}-field.emf", resource: field_emf }},',
        f'    {{ key: "{slug}-cue.qac", resource: cue_qac }},',
        '    { key: "actuation.vbc", resource: vbc },',
        '    { key: "surface-albedo.png", resource: surface_pbr_set.colour },',
        '    { key: "surface-normal.png", resource: surface_pbr_set.normal },',
        '    { key: "surface-orm.png", resource: surface_pbr_set.orm },',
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
    glow = model["glow"]
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.
// Plan {model["plan"]}. Clips: {clips}
// Basal datum y=0. Subterranean roots or mycelium stay below the collar. Non-violent.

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
        wavelength_nm: {model["wavelength_nm"]:.1f},
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let sway = clamp(wind_ms, 0.0, 16.0) * 0.03 * math.sin(two_pi * 0.35 * time_s);
    let bloom = 0.5 + 0.5 * math.sin(two_pi * 0.05 * time_s);
    let glow = {glow:.2f} * (0.5 + 0.5 * math.sin(two_pi * 0.2 * time_s));
    let hinge = 0.5 + 0.5 * math.sin(two_pi * 1.5 * time_s);
    return {{
        morph_wind_sway: sway,
        morph_bloom_or_turgor: bloom,
        morph_nocturnal_glow: glow,
        morph_labellum_hinge: hinge,
        clip_weight_rest: 1.0 - clamp(wind_ms / 8.0, 0.0, 1.0),
        unused_speed: speed_ms
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let proximity = if distance_m < 12.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: proximity,
        named_triggers: "{triggers}",
        pollinator_or_glow: proximity,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        phenology_or_night: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(moisture_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "{model["plan"]}",
        load_01: clamp(moisture_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} datum y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.0, 1.2, 2.5);
let sample_trigger = on_trigger(1.0, 6.0);
let sample_macro = on_macro(1.0, 0.7);
let sample_summary = summarize_observation(0.5, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    kind = "FungalSpecimen" if model["kingdom"] == "Fungi" else "FloraSpecimen"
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
    dwc:kingdom "{model["kingdom"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["plan"]}" ;
    eco:adultHeightM "{model["height_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "y_0" ;
    eco:subterraneanNetwork true ;
    eco:nonViolent true ;
    eco:wavelengthNm "{model["wavelength_nm"]}"^^xsd:decimal ;
    eco:hasSocket <{entity}#socket_root_or_mycelium> ;
    eco:hasSocket <{entity}#socket_pollinator_or_substrate> ;
    eco:hasSocket <{entity}#socket_inflorescence_or_cap> ;
    eco:hasSocket <{entity}#socket_inspect> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#SpecimenShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path eco:adultHeightM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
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
    asset_class = "fungus" if model["kingdom"] == "Fungi" else "flora"
    plenum = scaffold.render_plenum_manifest(
        model["slug"], "biosphere", asset_class, model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    tmin, tmax = true_bounds(model)
    span = max(span, tmax[1] - tmin[1], 0.02)
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.72, 0.02), 5)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 2.4, "looping": True, "stride_m": 0.0}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 12.0, "kind": "phenology_pollinator_or_glow"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:RootOrMycelium", "id": "socket_root_or_mycelium", "max_concurrent": 4},
        {"affordance_iri": "ecopunk:PollinatorOrSubstrate", "id": "socket_pollinator_or_substrate", "max_concurrent": 6},
        {"affordance_iri": "ecopunk:InflorescenceOrCap", "id": "socket_inflorescence_or_cap", "max_concurrent": 4},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    cue = plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]
    cue["entry"] = f"dist/{model['slug']}-cue.qac"
    cue["id"] = "cue.rustle_or_soft_body"
    cue["loudness_db_1m"] = 42.0
    plenum["sensory_spectral_acoustic"]["non_visual_stimuli"]["m64_entry"] = f"dist/{model['slug']}-substrate.m64"
    plenum["sensory_spectral_acoustic"]["wavelength_nm"] = model["wavelength_nm"]
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    plenum["physics_matter"]["dynamics"]["body_type"] = "kinematic_articulated"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size follows the public trait cache (reference extent {model["height_m"]} m, authored mass {model["mass"]} kg). Geometric interpretation for articulation, not a measured scan.

The root collar or mycelial core rests on y = 0.0 m. Taproot, lateral roots, or anastomosing hyphae continue below that datum. +Y is up and +Z is forward. Floral or pileus parts are separate from the stem so the SKL2 rig can sway, hinge, or pulse them.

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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-8000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1800:])


def _crc32c_update(crc: int, data: bytes) -> int:
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82F63B78 & (0 - (crc & 1)))
        crc &= 0xFFFFFFFF
    return crc


def _seal_whole_file_crc32c(buf: bytearray) -> None:
    buf[52:56] = b"\x00\x00\x00\x00"
    crc = _crc32c_update(0xFFFFFFFF, bytes(buf[:52]))
    crc = _crc32c_update(crc, b"\x00\x00\x00\x00")
    crc = _crc32c_update(crc, bytes(buf[56:]))
    crc = (~crc) & 0xFFFFFFFF
    buf[52:56] = crc.to_bytes(4, "little")


def graft_uv01(color_path: Path, uv_path: Path) -> None:
    """Copy the UV01 section onto the colored container. Mesh bytes match."""
    import struct

    color = bytearray(color_path.read_bytes())
    uv = uv_path.read_bytes()

    def rows_of(buf: bytes):
        sec_off, sec_cnt = struct.unpack_from("<II", buf, 56)
        rows = []
        for i in range(sec_cnt):
            rows.append(struct.unpack_from("<BBHIIIII", buf, sec_off + i * 24))
        return sec_off, rows

    _, uv_rows = rows_of(uv)
    uv_row = next(row for row in uv_rows if row[0] == 14)
    payload = uv[uv_row[3] : uv_row[3] + uv_row[4]]
    sec_off, rows = rows_of(color)
    if any(row[0] == 14 and row[4] > 0 for row in rows):
        return
    mesh = next(row for row in rows if row[0] == 1)
    uv_mesh = next(row for row in uv_rows if row[0] == 1)
    if color[mesh[3] : mesh[3] + mesh[4]] != uv[uv_mesh[3] : uv_mesh[3] + uv_mesh[4]]:
        raise RuntimeError(f"UV graft mesh mismatch for {color_path.name}")
    table_end = sec_off + (len(rows) + 1) * 24
    first_payload = min(row[3] for row in rows)
    if table_end > first_payload:
        raise RuntimeError(f"no section-table gap in {color_path.name}")
    new_off = len(color)
    color.extend(payload)
    struct.pack_into("<BBHIIIII", color, sec_off + len(rows) * 24, 14, uv_row[1], uv_row[2], new_off, len(payload), uv_row[5], uv_row[6], uv_row[7])
    struct.pack_into("<I", color, 60, len(rows) + 1)
    _seal_whole_file_crc32c(color)
    color_path.write_bytes(color)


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
        if (out / name).is_file():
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
    run_dir = RUNS / f"tw27-{slug}-{stamp}"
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
        timeout=1500,
    )
    install_export(model, export_dir, hmc)
    carrier = root / "dist" / "_uv-carrier.10d"
    graft_uv01(root / "dist" / f"{slug}-pbr.10d", carrier)
    carrier.unlink()
    hmc_size = (root / "dist" / f"{slug}.hmc").stat().st_size
    print(f"hmc_bytes {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes; cap is under 24 MiB")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


FLORA_TRIGGERS = [
    "trigger_wind_field_gust",
    "trigger_seasonal_phenology_bloom",
    "trigger_pollinator_visit",
    "trigger_inspect_specimen",
]
FLORA_CLIPS = ["CalmBreezeFoliarSway", "GustCanopyBend", "RootSlopeStrataSettle", "SeasonalFlushBloom"]
FLORA_MORPHS = ["SeasonalFlushBlossom", "DroughtLeafTurgorCurl", "BrowsedDefoliationRegrowth"]

CATALOG = [
    {
        "slug": "wahlenbergia-gloriosa",
        "title": "Royal Bluebell",
        "kingdom": "Plantae",
        "plan": "herb",
        "mass": 0.02,
        "tint": (0.16, 0.28, 0.86),
        "anthocyanin": 6.0,
        "glow": 0.0,
        "wavelength_nm": 460.0,
        "hz": (280.0, 720.0),
        "lat": -35.6,
        "lon": 148.9,
        "elev": 1100.0,
        "contacts": ("lateral_root_e", "lateral_root_w"),
        "required": ["bell_00", "leaf_00", "taproot", "pedicel_00"],
        "clips": FLORA_CLIPS,
        "triggers": FLORA_TRIGGERS,
        "morphs": FLORA_MORPHS,
        "blurb": "ACT floral emblem. A low rosette lifts several nodding royal-blue campanulate bells on thin pedicels. The taproot and laterals sit below the collar.",
    },
    {
        "slug": "telopea-speciosissima",
        "title": "New South Wales Waratah",
        "kingdom": "Plantae",
        "plan": "shrub",
        "mass": 3.5,
        "tint": (0.84, 0.05, 0.07),
        "anthocyanin": 28.0,
        "glow": 0.0,
        "wavelength_nm": 640.0,
        "hz": (160.0, 420.0),
        "lat": -33.7,
        "lon": 150.3,
        "elev": 420.0,
        "contacts": ("lateral_root_e", "lateral_root_w"),
        "required": ["bract_0_00", "leaf_00", "taproot", "cone_0", "lignotuber_crown"],
        "clips": FLORA_CLIPS,
        "triggers": FLORA_TRIGGERS,
        "morphs": FLORA_MORPHS + ["EpicormicPostFireResprout"],
        "blurb": "NSW floral emblem. A woody shrub carries domed crimson involucral heads above oblong foliar sprays. Subterranean roots spread from the collar.",
    },
    {
        "slug": "swainsona-formosa",
        "title": "Sturt Desert Pea",
        "kingdom": "Plantae",
        "plan": "prostrate_herb",
        "mass": 0.12,
        "tint": (0.88, 0.04, 0.06),
        "anthocyanin": 32.0,
        "glow": 0.0,
        "wavelength_nm": 650.0,
        "hz": (140.0, 360.0),
        "lat": -24.3,
        "lon": 131.6,
        "elev": 520.0,
        "contacts": ("lateral_root_e", "lateral_root_w"),
        "required": ["banner_00", "boss_00", "runner_z", "taproot"],
        "clips": ["ProstrateRunnerSway", "BannerFlutter", "RootSlopeStrataSettle", "SeasonalFlushBloom"],
        "triggers": FLORA_TRIGGERS,
        "morphs": FLORA_MORPHS,
        "blurb": "Arid prostrate pea. Grey-green runners carry upright scarlet banners, each with a black boss. Roots remain below the ground datum.",
    },
    {
        "slug": "nuytsia-floribunda",
        "title": "Western Australian Christmas Tree",
        "kingdom": "Plantae",
        "plan": "tree",
        "mass": 180.0,
        "tint": (0.96, 0.58, 0.08),
        "anthocyanin": 14.0,
        "glow": 0.0,
        "wavelength_nm": 590.0,
        "hz": (90.0, 280.0),
        "lat": -34.4,
        "lon": 118.2,
        "elev": 280.0,
        "contacts": ("lateral_root_e", "lateral_root_w"),
        "required": ["blossom_0_0", "trunk_00", "taproot", "bough_00"],
        "clips": ["CalmBreezeFoliarSway", "GustCanopyBend", "RootSlopeStrataSettle", "GoldenBlazeBloom"],
        "triggers": FLORA_TRIGGERS,
        "morphs": ["SeasonalFlushBlossom", "DroughtLeafTurgorCurl", "BoughDeflection"],
        "blurb": "Hemiparasitic tree of south-western Australia. The crown carries masses of orange-gold blossom over a pale trunk. The haustorial root fan is subterranean and does not bake a host tree.",
    },
    {
        "slug": "doryanthes-excelsa",
        "title": "Gymea Lily",
        "kingdom": "Plantae",
        "plan": "monocot",
        "mass": 6.0,
        "tint": (0.82, 0.07, 0.09),
        "anthocyanin": 22.0,
        "glow": 0.0,
        "wavelength_nm": 640.0,
        "hz": (110.0, 340.0),
        "lat": -34.1,
        "lon": 151.1,
        "elev": 80.0,
        "contacts": ("lateral_root_e", "lateral_root_w"),
        "required": ["floret_00", "strap_00", "scape_02", "taproot"],
        "clips": ["StrapLeafSway", "ScapeBend", "RootSlopeStrataSettle", "SeasonalFlushBloom"],
        "triggers": FLORA_TRIGGERS,
        "morphs": FLORA_MORPHS,
        "blurb": "Sydney sandstone lily. A basal fan of strap leaves sends a tall scape to a spherical red flower head about four metres up. Roots stay below the collar.",
    },
    {
        "slug": "pterostylis-nutans",
        "title": "Nodding Greenhood",
        "kingdom": "Plantae",
        "plan": "orchid",
        "mass": 0.008,
        "tint": (0.42, 0.72, 0.32),
        "anthocyanin": 4.0,
        "glow": 0.0,
        "wavelength_nm": 540.0,
        "hz": (320.0, 880.0),
        "lat": -37.2,
        "lon": 142.4,
        "elev": 380.0,
        "contacts": ("lateral_root_e", "lateral_root_w"),
        "required": ["hood_front", "labellum", "taproot", "scape"],
        "clips": ["HoodNodSway", "LabellumIrritableSnap", "RootSlopeStrataSettle", "SeasonalFlushBloom"],
        "triggers": FLORA_TRIGGERS + ["trigger_labellum_pollination_hinge"],
        "morphs": ["LabellumIrritableSnap", "SeasonalFlushBlossom", "DroughtLeafTurgorCurl"],
        "blurb": "A small orchid with a translucent green hood that nods forward. The irritable labellum is its own SKL2 hinge for the pollination snap. A shallow tuber and laterals sit underground.",
    },
    {
        "slug": "omphalotus-nidiformis",
        "title": "Ghost Fungus",
        "kingdom": "Fungi",
        "plan": "fungus",
        "mass": 0.08,
        "tint": (0.32, 0.86, 0.28),
        "anthocyanin": 0.0,
        "glow": 0.9,
        "wavelength_nm": 530.0,
        "hz": (70.0, 180.0),
        "lat": -38.7,
        "lon": 143.6,
        "elev": 180.0,
        "contacts": ("stump_flare_e", "stump_flare_w"),
        "required": ["cap_00", "gill_00_0", "stipe_00", "eucalypt_wood_base", "stump_flare_e"],
        "clips": ["CapMarginFlex", "GillSporeEase", "HyphalForageSway", "NocturnalGlowPulse"],
        "triggers": [
            "trigger_night_bioluminescence_glow",
            "trigger_substrate_moisture",
            "trigger_spore_release",
            "trigger_inspect_specimen",
        ],
        "morphs": ["NocturnalBioluminescencePulse", "CapMarginExpansion", "GillLamellaFlex"],
        "blurb": "Cream funnel caps in a cluster, with green-gold lamellae that carry the nocturnal 530 nm luciferin pulse. An anastomosing mycelial network spreads below the datum. No host log is baked; the substrate socket is open.",
    },
    {
        "slug": "mycena-interrupta",
        "title": "Pixies Parasol",
        "kingdom": "Fungi",
        "plan": "fungus",
        "mass": 0.0015,
        "tint": (0.05, 0.78, 0.95),
        "anthocyanin": 0.0,
        "glow": 0.08,
        "wavelength_nm": 490.0,
        "hz": (420.0, 960.0),
        "lat": -41.4,
        "lon": 145.3,
        "elev": 240.0,
        "contacts": ("hypha_e", "hypha_w"),
        "required": ["cap_00", "stipe_00", "hypha_e", "hypha_cross_ns"],
        "clips": ["ParasolClusterSway", "StipeBob", "HyphalForageSway", "CapTurgorPulse"],
        "triggers": ["trigger_substrate_moisture", "trigger_spore_release", "trigger_inspect_specimen", "trigger_wind_field_gust"],
        "morphs": ["CapCyanTurgor", "StipeElongation", "SeasonalFlushFruit"],
        "blurb": "A troop of tiny cyan caps on translucent stipes, the pixie parasol of wet forest wood. Mycelial hyphae anastomose under the cluster. The woody substrate is a socket, not a baked log.",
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
    if not wanted and len(models) != 8:
        raise SystemExit("catalog is not 8 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-27 wildflower and fungal repositories")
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
        tmin, tmax = true_bounds(model)
        print(
            f"== {model['slug']} parts={len(model['parts'])} tris={model['authored_triangles']} joints={len(model['joints'])} "
            f"aabb={aabb_min}..{aabb_max} true_y={tmin[1]:.3f}..{tmax[1]:.3f}",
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
