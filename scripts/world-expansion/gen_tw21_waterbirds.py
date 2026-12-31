#!/usr/bin/env python3
"""TW-21: eleven standalone Australian waterbird repositories.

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
from organic_loft_kit import loft_sections  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-21"
TRAITS = HERE / "trait-cache"

FOOT_TOKENS = ("toe", "web", "claw", "hallux", "tarsus")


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


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.55, metal=0.02):
    x0, x1 = _span(xa, xb, 0.0002)
    y0, y1 = _span(ya, yb, 0.00015)
    z0, z1 = _span(za, zb, 0.0002)
    parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.56, metal=0.02):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    length = math.sqrt(dx * dx + dy * dy + dz * dz)
    if length < 0.00045:
        bz = az + 0.00045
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


def sections_for(part) -> list:
    return part[3]


def part_bounds(part):
    xs, ys, zs = [], [], []
    for ring in part[3]:
        for point in ring:
            xs.append(point[0])
            ys.append(point[1])
            zs.append(point[2])
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


def model_aabb(model):
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.0002), 5) for v in maxs]


def centroid(part):
    points = [point for ring in part[3] for point in ring]
    count = float(len(points))
    return (
        sum(point[0] for point in points) / count,
        sum(point[1] for point in points) / count,
        sum(point[2] for point in points) / count,
    )


def bone_len(part):
    bounds = part_bounds(part)
    dx = bounds[1] - bounds[0]
    dy = bounds[3] - bounds[2]
    dz = bounds[5] - bounds[4]
    return max(0.0004, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def lift_to_ground(parts: list) -> list:
    low = min(part_bounds(part)[2] for part in parts)
    if abs(low) < 1e-8:
        return parts
    for _key, _parent, _kind, geom, _rgb, _rough, _metal, _semantic in parts:
        for ring in geom:
            for point in ring:
                point[1] = round(point[1] - low, 5)
    return parts


def tri_estimate(parts: list, samples: int = 2) -> int:
    total = 0
    for part in parts:
        sections = part[3]
        arity = len(sections[0])
        total += 2 * arity * (len(sections) - 1) * samples + 2 * arity
    return total


def P(point, length):
    return (point[0] * length, point[1] * length, point[2] * length)


def rad_of(frac, length):
    return max(0.0011, float(frac) * length)


def add_neck(parts, stations, radius, color):
    prev = "pelvis"
    count = len(stations) - 1
    for i in range(count):
        key = f"cervical_{i + 1:02d}"
        local = radius * (1.0 - 0.07 * i)
        add_tube(parts, key, prev, stations[i], stations[i + 1], local, color, "cervical_vertebra", 0.58, 0.01)
        prev = key
    return prev


def add_eyes(parts, head_tip, head_r, color):
    for side, sign in (("l", -1.0), ("r", 1.0)):
        center = (
            head_tip[0] + sign * head_r * 0.2,
            head_tip[1] + head_r * 0.15,
            head_tip[2] - head_r * 0.05,
        )
        outer = (center[0] + sign * head_r * 0.95, center[1], center[2] + head_r * 0.05)
        add_tube(parts, f"eye_{side}", "cranium", center, outer, max(0.0011, head_r * 0.28), color, "eye", 0.28, 0.04)


def add_wings(parts, length, shoulder, reach, radius, colors, style):
    sx, sy, sz = shoulder
    if style == "flipper":
        return
    segs = ("humerus", "ulna", "secondaries", "primaries")
    for side, sign in (("l", -1.0), ("r", 1.0)):
        shoulder_m = (sign * sx * length, sy * length, sz * length)
        pts = [shoulder_m]
        for i in range(4):
            t = (i + 1) / 4.0
            if style == "open":
                pts.append(
                    (
                        shoulder_m[0] + sign * reach * length * t,
                        shoulder_m[1] - 0.02 * length * t,
                        shoulder_m[2] - reach * length * 0.22 * t,
                    )
                )
            else:
                pts.append(
                    (
                        shoulder_m[0] + sign * radius * (0.35 - 0.2 * t),
                        shoulder_m[1] - 0.025 * length * t,
                        shoulder_m[2] - reach * length * t,
                    )
                )
        prev = "pelvis"
        for i, name in enumerate(segs):
            key = f"{name}_{side}"
            add_tube(
                parts,
                key,
                prev,
                pts[i],
                pts[i + 1],
                radius * (1.0 - 0.12 * i),
                colors[i],
                "remex",
                0.6,
                0.02,
            )
            prev = key


def add_legs(parts, length, hip, knee, ankle, radius, reach, color, web, claws):
    toe_r = max(0.0011, radius * 0.62)
    toe_y = toe_r
    for side, sign in (("l", -1.0), ("r", 1.0)):
        hip_m = (sign * hip[0] * length, hip[1] * length, hip[2] * length)
        knee_m = (sign * knee[0] * length, knee[1] * length, knee[2] * length)
        ankle_m = (sign * ankle[0] * length, ankle[1] * length, ankle[2] * length)
        foot = (ankle_m[0], max(radius * 0.9, toe_y), ankle_m[2] + 0.012 * length)
        femur = f"femur_{side}"
        tibia = f"tibiotarsus_{side}"
        tarsus = f"tarsometatarsus_{side}"
        add_tube(parts, femur, "pelvis", hip_m, knee_m, radius, color, "femur", 0.5, 0.02)
        add_tube(parts, tibia, femur, knee_m, ankle_m, radius * 0.82, color, "tibiotarsus", 0.5, 0.02)
        add_tube(parts, tarsus, tibia, ankle_m, foot, radius * 0.7, color, "tarsometatarsus", 0.48, 0.02)
        mid = (foot[0], toe_y, foot[2] + reach * length)
        inner = (foot[0] - sign * reach * length * 0.42, toe_y, foot[2] + reach * length * 0.72)
        outer = (foot[0] + sign * reach * length * 0.42, toe_y, foot[2] + reach * length * 0.72)
        hallux = (foot[0], toe_y, foot[2] - reach * length * 0.38)
        add_tube(parts, f"toe_mid_{side}", tarsus, foot, mid, toe_r, color, "toe", 0.46, 0.02)
        add_tube(parts, f"toe_inner_{side}", tarsus, foot, inner, toe_r * 0.85, color, "toe", 0.46, 0.02)
        add_tube(parts, f"toe_outer_{side}", tarsus, foot, outer, toe_r * 0.85, color, "toe", 0.46, 0.02)
        add_tube(parts, f"hallux_{side}", tarsus, foot, hallux, toe_r * 0.7, color, "hallux", 0.46, 0.02)
        if claws:
            claw_r = toe_r * 0.45
            add_tube(
                parts,
                f"claw_mid_{side}",
                f"toe_mid_{side}",
                mid,
                (mid[0], toe_y, mid[2] + reach * length * 0.28),
                claw_r,
                (0.08, 0.08, 0.09),
                "claw",
                0.32,
                0.08,
            )
        if web:
            spread = max(reach * length * 0.55, 0.004)
            add_box(
                parts,
                f"web_{side}",
                tarsus,
                foot[0] - spread,
                foot[0] + spread,
                toe_y * 0.25,
                toe_y * 0.85,
                foot[2] + reach * length * 0.05,
                foot[2] + reach * length * 0.92,
                color,
                "interdigital_web",
                0.4,
                0.03,
            )


def add_authored(parts, length, ops, colors):
    for op in ops:
        kind = op[0]
        if kind == "tube":
            _, key, parent, a, b, radius, color_key = op
            add_tube(
                parts,
                key,
                parent,
                P(a, length),
                P(b, length),
                rad_of(radius, length),
                colors[color_key],
                key,
                0.42 if "bill" in key or "gular" in key else 0.58,
                0.03,
            )
        elif kind == "box":
            _, key, parent, bounds, color_key = op
            x0, x1, y0, y1, z0, z1 = bounds
            add_box(
                parts,
                key,
                parent,
                x0 * length,
                x1 * length,
                y0 * length,
                y1 * length,
                z0 * length,
                z1 * length,
                colors[color_key],
                key,
                0.4,
                0.03,
            )
        else:
            raise RuntimeError(kind)


def _mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def _resample(points, count):
    points = [tuple(point) for point in points]
    if len(points) == count:
        return points
    last = len(points) - 1
    out = []
    for i in range(count):
        pos = (i / (count - 1)) * last
        i0 = min(last - 1, int(math.floor(pos)))
        frac = pos - i0
        a, b = points[i0], points[i0 + 1]
        out.append(tuple(a[k] * (1.0 - frac) + b[k] * frac for k in range(3)))
    return out


def s_points(start, end, bow_y, bow_z, count=18):
    points = []
    for i in range(count):
        t = i / (count - 1)
        blend = t * t * (3.0 - 2.0 * t)
        x = start[0] + (end[0] - start[0]) * blend
        y = start[1] + (end[1] - start[1]) * blend + bow_y * math.sin(math.pi * t)
        z = start[2] + (end[2] - start[2]) * t + bow_z * math.sin(2.0 * math.pi * t)
        points.append((x, y, z))
    return points


class Sculpt:
    """Body-unit cubic lofts. Every ring is 16..20 vertices with a 20% joint collar."""

    def __init__(self, colors, length):
        self.colors = colors
        self.L = float(length)
        self.parts = []

    def scale(self, value):
        return float(value) * self.L

    def point(self, x, y, z):
        return (self.scale(x), self.scale(y), self.scale(z))

    def add(self, key, parent, rows, color, semantic, rough=0.56, metal=0.02, kind="ellipse", frame="lateral", k=18, **ring_kw):
        if len(rows) < 3:
            raise ValueError(f"{key} needs at least 3 stations")
        spine = []
        for x, y, z, rx, ry in rows:
            spine.append((self.point(x, y, z), max(self.scale(0.0016), self.scale(rx)), max(self.scale(0.0016), self.scale(ry))))
        sections = loft_sections(spine, k=k, kind=kind, frame=frame, collar_frac=0.20, **ring_kw)
        rgb = self.colors[color] if isinstance(color, str) else tuple(color)
        self.parts.append((key, parent, "loft", sections, rgb, rough, metal, semantic))
        return key

    def add_raw(self, key, parent, sections, color, semantic, rough=0.46, metal=0.02):
        rgb = self.colors[color] if isinstance(color, str) else tuple(color)
        self.parts.append((key, parent, "loft", sections, rgb, rough, metal, semantic))

    def neck(self, stations, r0, r1, color="neck"):
        stations = _resample(stations, 18)
        rows = []
        for index, (x, y, z) in enumerate(stations):
            t = index / 17.0
            radius = r0 * (1.0 - t) + r1 * t
            rows.append((x, y, z, radius, radius * 0.94))
        previous = self.add("cervical_01", "pelvis", rows, color, "cervical_vertebra", rough=0.58, k=18)
        # Each collar starts on the previous collar's centre station and ends on the next,
        # at nearly the full neck radius, so the chain shares vertices instead of floating.
        anchors = (0, 4, 8, 12, 15, 17)
        for name_i, (start_i, end_i) in enumerate(zip(anchors, anchors[1:]), start=2):
            collar = []
            for sample in (start_i, (start_i + end_i) // 2, end_i):
                t = sample / 17.0
                radius = (r0 * (1.0 - t) + r1 * t) * 0.92
                x, y, z = stations[sample]
                collar.append((x, y, z, radius, radius * 0.94))
            previous = self.add(f"cervical_{name_i:02d}", previous, collar, color, "cervical_vertebra", rough=0.58, k=18)
        return previous

    def eyes(self, center, radius):
        cx, cy, cz = center
        for side, sign in (("l", -1.0), ("r", 1.0)):
            self.add(
                f"eye_{side}", "cranium",
                [
                    (cx + sign * radius * 0.55, cy, cz - radius * 0.1, radius * 0.28, radius * 0.22),
                    (cx + sign * radius * 0.78, cy + radius * 0.02, cz + radius * 0.15, radius * 0.36, radius * 0.30),
                    (cx + sign * radius * 0.98, cy, cz + radius * 0.38, radius * 0.16, radius * 0.14),
                ],
                "eye", "eye", rough=0.2, metal=0.05, k=16,
            )
            self.add(
                f"pupil_{side}", f"eye_{side}",
                [
                    (cx + sign * radius * 0.82, cy, cz + radius * 0.12, radius * 0.12, radius * 0.10),
                    (cx + sign * radius * 0.96, cy, cz + radius * 0.28, radius * 0.08, radius * 0.07),
                    (cx + sign * radius * 1.05, cy, cz + radius * 0.40, radius * 0.035, radius * 0.03),
                ],
                (0.02, 0.018, 0.02), "pupil", rough=0.1, metal=0.02, k=16,
            )

    def feather(self, key, parent, origin, tip, chord, thick, color, semantic="remex", arch=0.0, k=16, planar=False):
        """Feather vane. planar keeps the chord in-plane (ry) and the thickness vertical (rx) on a lateral wing."""
        rows = []
        for i in range(5):
            t = i / 4.0
            x = origin[0] + (tip[0] - origin[0]) * t
            y = origin[1] + (tip[1] - origin[1]) * t + arch * math.sin(math.pi * t)
            z = origin[2] + (tip[2] - origin[2]) * t
            if i == 0:
                width = chord * 0.62
            elif i == 4:
                width = chord * 0.10
            else:
                width = chord * math.sin(math.pi * (t ** 0.62)) * (1.0 - 0.12 * t)
            thin = thick * (1.15 - 0.45 * t)
            if planar:
                rows.append((x, y, z, max(0.0022, thin), max(0.004, width)))
            else:
                rows.append((x, y, z, max(0.0035, width), max(0.0022, thin)))
        return self.add(key, parent, rows, color, semantic, rough=0.62, k=k)

    def panel(self, key, parent, origin, tip, chord, thick, color, semantic="secondary", arch=0.0, k=16):
        """Spanwise cambered wing panel. Chord stays open so the arm is a surface, not a stick."""
        rows = []
        for i in range(5):
            t = i / 4.0
            x = origin[0] + (tip[0] - origin[0]) * t
            y = origin[1] + (tip[1] - origin[1]) * t + arch * math.sin(math.pi * t)
            z = origin[2] + (tip[2] - origin[2]) * t
            wide = chord * (0.88 + 0.08 * math.sin(math.pi * t))
            thin = thick * (1.05 - 0.25 * t)
            rows.append((x, y, z, max(0.0024, thin), max(0.008, wide)))
        return self.add(key, parent, rows, color, semantic, rough=0.58, k=k)

    def axial(self, y, z0, z1, rx, ry):
        rows = []
        for i in range(8):
            t = i / 7.0
            profile = 0.40 + 0.60 * math.sin(math.pi * (t ** 0.82)) ** 0.9
            rows.append((0.0, y + 0.018 * math.sin(math.pi * t), z0 + (z1 - z0) * t, rx * profile, ry * profile))
        self.add("pelvis", None, rows, "body", "trunk_pelvis", rough=0.62, k=20)
        breast = []
        for i in range(6):
            t = i / 5.0
            z = z0 + (z1 - z0) * (0.28 + 0.62 * t)
            profile = 0.62 + 0.28 * math.sin(math.pi * t)
            breast.append((0.0, y - rx * 0.42, z, rx * 0.46 * profile, ry * 0.70 * profile))
        self.add("breast", "pelvis", breast, "belly", "breast", rough=0.56, k=18)
        self.add(
            "rump", "pelvis",
            [
                (0.0, y + 0.012, z0 + 0.05, rx * 0.52, ry * 0.48),
                (0.0, y + 0.02, z0 - 0.03, rx * 0.36, ry * 0.32),
                (0.0, y + 0.028, z0 - 0.10, rx * 0.20, ry * 0.18),
            ],
            "body", "rump", rough=0.6, k=18,
        )

    def tail(self, base, length, spread, color="tail", count=7, lift=0.045, chord=0.030):
        bx, by, bz = base
        for i in range(count):
            u = i / (count - 1)
            side = (u - 0.5) * 2.0
            origin = (bx + side * spread * 0.15, by, bz)
            tip = (bx + side * spread, by + lift * (1.0 - abs(side) * 0.65), bz - length)
            key = "tail_c" if i == count // 2 else f"rectrix_{i:02d}"
            self.feather(key, "rump", origin, tip, chord, 0.0045, color, semantic="rectrix", arch=lift * 0.35)

    def head(self, parent, neck_end, radius, color="head"):
        x, y, z = neck_end
        self.add(
            "cranium", parent,
            [
                (x, y, z, radius * 0.70, radius * 0.66),
                (x, y + radius * 0.08, z + radius * 0.55, radius * 1.05, radius * 0.96),
                (x, y + radius * 0.02, z + radius * 1.15, radius * 0.82, radius * 0.74),
                (x, y - radius * 0.05, z + radius * 1.62, radius * 0.40, radius * 0.38),
            ],
            color, "cranium", rough=0.48, k=18,
        )
        self.eyes((x, y + radius * 0.1, z + radius * 0.9), radius)
        return (x, y - radius * 0.02, z + radius * 1.5)

    def bill(self, start, length, radius, drop, color="bill", color2="bill2", hook=0.0):
        if isinstance(color2, str) and color2 not in self.colors:
            color2 = color
        sx, sy, sz = start
        upper, lower = [], []
        for i in range(6):
            t = i / 5.0
            z = sz + length * t
            y = sy - drop * (t ** 1.35) - hook * max(0.0, t - 0.55) ** 2 * 3.2
            wide = radius * (1.05 - 0.6 * t)
            thick = radius * (0.62 - 0.28 * t)
            upper.append((sx, y, z, max(0.0026, thick), max(0.0026, wide)))
            lower.append((sx, y - radius * 0.62, z * 0.08 + (sz + length * t) * 0.92, max(0.0022, thick * 0.7), max(0.0022, wide * 0.8)))
        self.add("maxilla", "cranium", upper, color, "maxilla", rough=0.36, metal=0.05, k=18)
        self.add("mandible", "cranium", lower, color2, "mandible", rough=0.38, metal=0.04, k=18)

    def ibis_bill(self, start):
        sx, sy, sz = start
        arc = []
        for i in range(12):
            t = i / 11.0
            z = sz + 0.20 * math.sin(t * 1.2)
            y = sy - 0.006 - 0.18 * (t ** 1.45)
            radius = 0.011 * (1.0 - 0.66 * t)
            arc.append((sx, y, z, max(0.0028, radius), max(0.0024, radius * 0.72)))
        previous = "cranium"
        for start_i, stop_i, key in ((0, 5, "bill_01"), (3, 8, "bill_02"), (6, 12, "bill_03")):
            previous = self.add(key, previous, arc[start_i:stop_i], "bill", "bill", rough=0.32, metal=0.05, k=16)
        self.add(
            "mandible", "cranium",
            [
                (sx, sy - 0.012, sz, 0.007, 0.006),
                (sx, sy - 0.045, sz + 0.08, 0.005, 0.0045),
                (sx, sy - 0.09, sz + 0.13, 0.0034, 0.003),
            ],
            "bill2", "mandible", rough=0.34, k=16,
        )

    def _arm(self, side, sign, sx, sy, sz, reach, open_span, colors):
        """Humerus and ulna polylines. Feather roots are copied off these stations so they share a centre."""
        h0 = (sign * sx, sy + 0.012, sz)
        h1 = (sign * sx * 0.90, sy - 0.004, sz - reach * 0.16)
        h2 = (sign * sx * 0.78, sy - 0.014, sz - reach * 0.34)
        u0 = (sign * sx * 0.78, sy - 0.014, sz - reach * 0.32)
        u1 = (sign * (sx * 0.60 + open_span * 0.18), sy - 0.020, sz - reach * 0.52)
        u2 = (sign * (sx * 0.46 + open_span * 0.38), sy - 0.030, sz - reach * 0.70)
        self.add(
            f"humerus_{side}", "pelvis",
            [(*h0, 0.032, 0.016), (*h1, 0.026, 0.014), (*h2, 0.020, 0.011)],
            colors[0], "humerus", rough=0.6, k=16,
        )
        self.add(
            f"ulna_{side}", f"humerus_{side}",
            [(*u0, 0.022, 0.012), (*u1, 0.018, 0.010), (*u2, 0.012, 0.007)],
            colors[1], "ulna", rough=0.58, k=16,
        )
        return (h0, h1, h2), (u0, u1, u2)

    def _soaring_wings(self, shoulder, half):
        """Spread cambered chord. Stations stay strongly spanwise so the loft frame does not flip into shards."""
        sx, sy, sz = shoulder
        chord = 0.34 * half
        thick = max(0.0035, chord * 0.035)
        colors = [self.colors["wing0"], self.colors["wing1"], self.colors["wing2"], self.colors["wing3"]]
        for side, sign in (("l", -1.0), ("r", 1.0)):
            shoulder_p = (sign * sx, sy + 0.006, sz)
            elbow = (sign * half * 0.42, sy + 0.012, sz - chord * 0.04)
            wrist = (sign * half * 0.70, sy + 0.008, sz - chord * 0.06)
            mid_h = _mix(shoulder_p, elbow, 0.5)
            mid_u = _mix(elbow, wrist, 0.5)
            self.add(
                f"humerus_{side}", "pelvis",
                [(*shoulder_p, 0.016, 0.010), (*mid_h, 0.013, 0.008), (*elbow, 0.011, 0.007)],
                colors[0], "humerus", rough=0.58, k=16,
            )
            self.add(
                f"ulna_{side}", f"humerus_{side}",
                [(*elbow, 0.012, 0.008), (*mid_u, 0.010, 0.006), (*wrist, 0.008, 0.005)],
                colors[1], "ulna", rough=0.56, k=16,
            )
            self.panel(
                f"covert_{side}_00", f"humerus_{side}", shoulder_p, elbow,
                chord * 0.92, thick, colors[2], semantic="covert", arch=chord * 0.06,
            )
            self.panel(
                f"covert_{side}_01", f"humerus_{side}", mid_h, _mix(elbow, wrist, 0.35),
                chord * 0.78, thick * 0.9, colors[2], semantic="covert", arch=chord * 0.05,
            )
            for i, origin in enumerate((shoulder_p, mid_h, elbow)):
                tip = (sign * half * (0.40 + 0.14 * i), origin[1] + 0.004, origin[2] - chord * 0.08)
                self.panel(
                    f"secondary_{side}_{i:02d}", f"humerus_{side}", origin, tip,
                    chord * (0.88 - 0.08 * i), thick, colors[2], arch=chord * 0.05,
                )
            slots = (-0.22, -0.06, 0.10, 0.26)
            origins = (wrist, mid_u, elbow, wrist)
            for i, slot in enumerate(slots):
                u = i / 3.0
                origin = origins[i]
                tip = (
                    sign * half * (0.92 + 0.035 * u),
                    origin[1] + 0.004 + 0.012 * u,
                    origin[2] + slot * chord * 0.18,
                )
                key = f"primaries_{side}" if i == 0 else f"primary_{side}_{i:02d}"
                self.feather(
                    key, f"ulna_{side}", origin, tip, chord * (0.55 - 0.08 * u), thick * 0.85,
                    colors[3], arch=chord * 0.04, planar=True,
                )

    def _tertial_wings(self, shoulder, reach):
        """Folded black wing with mahogany coverts and flat white primary tips."""
        sx, sy, sz = shoulder
        dark = self.colors["body"]
        mid = (0.22, 0.16, 0.12)
        white = (0.95, 0.94, 0.90)
        for side, sign in (("l", -1.0), ("r", 1.0)):
            (h0, h1, h2), (u0, u1, u2) = self._arm(side, sign, sx, sy, sz, reach, 0.02, [dark, mid, dark, dark])
            for i, station in enumerate((h0, h1, h2)):
                tip = (
                    sign * (sx + 0.012 + 0.006 * i),
                    station[1] - 0.008,
                    station[2] - reach * (0.16 + 0.04 * i),
                )
                self.feather(
                    f"secondary_{side}_{i:02d}", f"humerus_{side}", station, tip,
                    0.036, 0.005, mid, arch=0.006, planar=True,
                )
            # Flat folded primaries, broad in side view and thin across the flank.
            for i, station in enumerate((u0, u1, u2)):
                key = f"primaries_{side}" if i == 0 else f"primary_{side}_{i:02d}"
                self.add(
                    key, f"ulna_{side}",
                    [
                        (station[0], station[1], station[2], 0.010, 0.006),
                        (station[0] + sign * 0.006, station[1] + 0.012, station[2] - 0.045, 0.026, 0.005),
                        (station[0] + sign * 0.010, station[1] + 0.006, station[2] - 0.095, 0.008, 0.003),
                    ],
                    white, "remex", rough=0.48, k=16, frame="up",
                )
            for i, station in enumerate((h0, h1)):
                tip = (sign * (sx + 0.006), station[1] - 0.004, station[2] - reach * (0.08 + 0.03 * i))
                self.feather(
                    f"covert_{side}_{i:02d}", f"humerus_{side}", station, tip,
                    0.024, 0.003, mid, semantic="covert", arch=0.003, planar=True,
                )

    def wings(self, shoulder, reach, curl=0.0, open_span=0.0, n_prim=4, n_sec=3, n_cov=2, style="folded", half_span=0.0):
        if style == "soaring":
            self._soaring_wings(shoulder, half_span if half_span > 0.2 else max(open_span, 0.8))
            return
        if style == "tertial":
            self._tertial_wings(shoulder, reach)
            return
        sx, sy, sz = shoulder
        colors = [self.colors["wing0"], self.colors["wing1"], self.colors["wing2"], self.colors["wing3"]]
        for side, sign in (("l", -1.0), ("r", 1.0)):
            (h0, h1, h2), (u0, u1, u2) = self._arm(side, sign, sx, sy, sz, reach, open_span, colors)
            hum_stations = (h0, h1, h2, h1)
            ulna_stations = (u2, u1, u0, u2)
            for i in range(n_prim):
                u = i / max(1, n_prim - 1)
                key = f"primaries_{side}" if i == 0 else f"primary_{side}_{i:02d}"
                origin = ulna_stations[min(i, len(ulna_stations) - 1)]
                tip = (
                    sign * (sx * 0.30 + open_span * (0.7 + u) + 0.025 * u),
                    sy - 0.045 - 0.02 * u + curl * 0.08,
                    sz - reach * (0.98 + 0.42 * (1.0 - abs(u - 0.3))),
                )
                color = colors[3] if u > 0.5 else colors[2]
                self.feather(key, f"ulna_{side}", origin, tip, 0.048 - 0.012 * u, 0.006, color, planar=True)
            for i in range(n_sec):
                u = i / max(1, n_sec - 1)
                origin = hum_stations[min(i, 2)]
                tip = (
                    sign * (sx * 0.98 + 0.02),
                    sy + curl * math.sin(math.pi * (0.2 + 0.8 * u)) - 0.01,
                    sz - reach * (0.70 + 0.12 * u),
                )
                color = colors[2] if curl > 0.08 or i % 2 == 0 else colors[1]
                self.feather(
                    f"secondary_{side}_{i:02d}", f"humerus_{side}", origin, tip, 0.052, 0.006, color,
                    arch=curl * 0.22, planar=True,
                )
            for i in range(n_cov):
                u = (i + 1) / (n_cov + 1.0)
                origin = _mix(h0, h1, 0.25 + 0.35 * i)
                tip = (sign * sx * 1.08, sy - 0.008, sz - reach * (0.26 + 0.16 * u))
                self.feather(
                    f"covert_{side}_{i:02d}", f"humerus_{side}", origin, tip, 0.038, 0.005, colors[0],
                    semantic="covert", planar=True,
                )

    def legs(self, hip, knee, ankle, radius, toe_reach, web=False, claws=False):
        toe_r = max(0.0075, radius * 0.42)
        for side, sign in (("l", -1.0), ("r", 1.0)):
            foot = (sign * hip[0] * 0.92, toe_r, ankle[2] + 0.02)
            self.add(
                f"femur_{side}", "pelvis",
                [
                    (sign * hip[0] * 0.72, hip[1] + radius * 0.35, hip[2], radius * 1.25, radius * 1.05),
                    (sign * (hip[0] + knee[0]) * 0.5, (hip[1] + knee[1]) * 0.5, (hip[2] + knee[2]) * 0.5, radius * 0.78, radius * 0.7),
                    (sign * knee[0], knee[1], knee[2], radius * 0.64, radius * 0.58),
                ],
                "leg", "femur", rough=0.5, k=16,
            )
            self.add(
                f"tibiotarsus_{side}", f"femur_{side}",
                [
                    (sign * knee[0], knee[1], knee[2], radius * 0.62, radius * 0.56),
                    (sign * ankle[0], (knee[1] + ankle[1]) * 0.5, ankle[2], radius * 0.42, radius * 0.38),
                    (sign * ankle[0], ankle[1], ankle[2], radius * 0.32, radius * 0.30),
                ],
                "leg", "tibiotarsus", rough=0.48, k=16,
            )
            self.add(
                f"tarsometatarsus_{side}", f"tibiotarsus_{side}",
                [
                    (sign * ankle[0], ankle[1], ankle[2], radius * 0.30, radius * 0.28),
                    (sign * ankle[0] * 0.96, max(toe_r * 3.2, ankle[1] * 0.45), ankle[2] + 0.01, radius * 0.22, radius * 0.2),
                    (foot[0], toe_r * 2.4, foot[2], radius * 0.18, radius * 0.16),
                ],
                "leg", "tarsometatarsus", rough=0.46, k=16,
            )
            toes = (
                ("toe_mid", 0.0, 1.0, 1.0),
                ("toe_inner", -sign * 0.42, 0.70, 0.82),
                ("toe_outer", sign * 0.42, 0.70, 0.82),
                ("hallux", sign * 0.08, -0.42, 0.62),
            )
            for name, x_bias, z_bias, scale in toes:
                tip = (foot[0] + x_bias * toe_reach, toe_r, foot[2] + z_bias * toe_reach)
                self.add(
                    f"{name}_{side}", f"tarsometatarsus_{side}",
                    [
                        (foot[0], toe_r, foot[2], toe_r * scale, toe_r * 0.75 * scale),
                        ((foot[0] + tip[0]) * 0.5, toe_r, (foot[2] + tip[2]) * 0.5, toe_r * 0.72 * scale, toe_r * 0.55 * scale),
                        (tip[0], toe_r, tip[2], toe_r * 0.38 * scale, toe_r * 0.3 * scale),
                    ],
                    "leg", name, rough=0.44, k=16,
                )
                if claws and name == "toe_mid":
                    self.add(
                        f"claw_mid_{side}", f"toe_mid_{side}",
                        [
                            (tip[0], toe_r, tip[2], toe_r * 0.42, toe_r * 0.32),
                            (tip[0], toe_r * 0.95, tip[2] + toe_reach * 0.16, toe_r * 0.28, toe_r * 0.2),
                            (tip[0], toe_r * 0.9, tip[2] + toe_reach * 0.30, toe_r * 0.12, toe_r * 0.1),
                        ],
                        (0.08, 0.08, 0.09), "claw", rough=0.28, metal=0.08, k=16,
                    )
            if web:
                self.web(side, foot, toe_reach)

    def web(self, side, foot, reach):
        fx, _fy, fz = self.point(*foot)
        reach_m = self.scale(reach)
        thick = max(0.0016, self.scale(0.0035))
        width = max(0.012, reach_m * 0.95)
        length = max(0.012, reach_m)
        sections = []
        for yoff in (-0.3, 0.15, 0.55):
            ring = []
            for i in range(18):
                ang = 2.0 * math.pi * i / 18.0
                wave = 1.0 + 0.08 * math.cos(3.0 * ang)
                ring.append([
                    round(fx + math.cos(ang) * width * 0.52 * wave, 5),
                    round(thick * (1.15 + yoff), 5),
                    round(fz + length * 0.25 + math.sin(ang) * length * 0.62 * wave, 5),
                ])
            sections.append(ring)
        self.add_raw(f"web_{side}", f"tarsometatarsus_{side}", sections, "leg", "interdigital_web", rough=0.4, metal=0.03)


def _features(bird, prof, beak, neck_end, head_r):
    feats = prof["features"]
    bx, by, bz = beak
    bill_len, bill_r, _drop = prof["bill"]
    if "band" in feats:
        # Subterminal white bar on the bill itself. No dorsal pancake.
        drop = prof["bill"][2]

        def y_at(t):
            return by - drop * (t ** 1.35)

        bird.add(
            "bill_band", "maxilla",
            [
                (bx, y_at(0.62), bz + bill_len * 0.62, bill_r * 0.55, bill_r * 1.35),
                (bx, y_at(0.78), bz + bill_len * 0.78, bill_r * 0.48, bill_r * 1.55),
                (bx, y_at(0.92), bz + bill_len * 0.92, bill_r * 0.30, bill_r * 1.15),
            ],
            "band", "bill_band", rough=0.3, k=16,
        )
    if "mane" in feats:
        hy, hz = neck_end[1] + head_r * 0.2, neck_end[2] + head_r * 0.2
        bird.feather("mane_01", "cranium", (0.0, hy, hz), (0.0, hy + 0.09, hz - 0.05), 0.02, 0.004, "mane", arch=0.045)
        bird.feather("mane_02", "mane_01", (-0.012, hy + 0.02, hz), (-0.03, hy + 0.08, hz - 0.04), 0.014, 0.003, "mane", arch=0.03)
        bird.feather("mane_03", "mane_01", (0.012, hy + 0.02, hz), (0.03, hy + 0.08, hz - 0.04), 0.014, 0.003, "mane", arch=0.03)
    if "stripes" in feats:
        hy, hz = neck_end[1] + head_r * 0.25, neck_end[2] + head_r * 0.35
        for side, sign in (("l", -1.0), ("r", 1.0)):
            bird.add(
                f"supercilium_{side}", "cranium",
                [
                    (sign * 0.014, hy + 0.014, hz, 0.012, 0.008),
                    (sign * 0.022, hy + 0.016, hz + head_r * 0.9, 0.014, 0.009),
                    (sign * 0.026, hy + 0.010, hz + head_r * 1.5, 0.008, 0.006),
                ],
                "stripe", "supercilium", rough=0.48, k=16,
            )
            bird.add(
                f"cheek_stripe_{side}", "cranium",
                [
                    (sign * 0.02, hy - 0.02, hz, 0.011, 0.008),
                    (sign * 0.028, hy - 0.018, hz + head_r, 0.013, 0.009),
                    (sign * 0.032, hy - 0.022, hz + head_r * 1.45, 0.008, 0.006),
                ],
                "stripe", "cheek_stripe", rough=0.48, k=16,
            )
    if "wattles" in feats:
        for side, sign in (("l", -1.0), ("r", 1.0)):
            bird.add(
                f"wattle_{side}", "cranium",
                [
                    (sign * 0.02, by + 0.01, bz, 0.014, 0.010),
                    (sign * 0.032, by - 0.055, bz + 0.02, 0.020, 0.012),
                    (sign * 0.036, by - 0.11, bz + 0.028, 0.009, 0.006),
                ],
                "wattle", "wattle", rough=0.36, k=16, kind="scallop", lobes=5, amplitude=0.14,
            )
    if "pouch" in feats:
        bird.add(
            "gular_upper", "mandible",
            [
                (bx, by - 0.02, bz + bill_len * 0.15, 0.018, 0.030),
                (bx, by - 0.055, bz + bill_len * 0.38, 0.028, 0.046),
                (bx, by - 0.07, bz + bill_len * 0.52, 0.020, 0.034),
            ],
            "pouch", "gular", rough=0.42, k=18,
        )
        bird.add(
            "gular_pouch", "gular_upper",
            [
                (bx, by - 0.06, bz + bill_len * 0.25, 0.022, 0.040),
                (bx, by - 0.12, bz + bill_len * 0.42, 0.036, 0.062),
                (bx, by - 0.155, bz + bill_len * 0.5, 0.030, 0.052),
                (bx, by - 0.11, bz + bill_len * 0.34, 0.016, 0.030),
            ],
            "pouch", "gular_pouch", rough=0.4, k=20,
        )
    if "spoon" in feats:
        bird.add(
            "bill_spoon", "maxilla",
            [
                (bx, by - 0.004, bz + bill_len * 0.58, 0.007, 0.014),
                (bx, by - 0.008, bz + bill_len * 0.74, 0.009, 0.042),
                (bx, by - 0.012, bz + bill_len * 0.88, 0.011, 0.078),
                (bx, by - 0.014, bz + bill_len * 0.98, 0.008, 0.070),
                (bx, by - 0.010, bz + bill_len * 1.06, 0.004, 0.028),
            ],
            "bill", "bill_spoon", rough=0.34, metal=0.06, k=20, kind="superellipse",
        )
    if "plumes" in feats:
        for i, sign in enumerate((-1.0, -0.3, 0.3, 1.0)):
            bird.feather(
                f"nuchal_{i:02d}", "cranium",
                (sign * 0.01, neck_end[1] + head_r * 0.4, neck_end[2]),
                (sign * 0.04, neck_end[1] + head_r * 0.9, neck_end[2] - head_r * 0.8),
                0.016, 0.003, "head", arch=0.03,
            )
    if "face" in feats:
        bird.add(
            "face_patch", "cranium",
            [
                (0.0, by + head_r * 0.15, bz - head_r * 0.1, 0.008, 0.012),
                (0.0, by + head_r * 0.22, bz + head_r * 0.15, 0.010, 0.016),
                (0.0, by + head_r * 0.12, bz + head_r * 0.35, 0.006, 0.008),
            ],
            "face", "face_patch", rough=0.4, k=16,
        )
    if "hook" in feats:
        bird.add(
            "bill_hook", "maxilla",
            [
                (bx, by - 0.004, bz + bill_len * 0.82, bill_r * 0.4, bill_r * 0.48),
                (bx, by - 0.02, bz + bill_len * 0.96, bill_r * 0.28, bill_r * 0.32),
                (bx, by - 0.055, bz + bill_len * 0.9, bill_r * 0.12, bill_r * 0.14),
            ],
            "bill", "bill_hook", rough=0.32, metal=0.06, k=16,
        )
    if "stripe" in feats:
        for side, sign in (("l", -1.0), ("r", 1.0)):
            bird.add(
                f"eye_stripe_{side}", "cranium",
                [
                    (sign * 0.012, neck_end[1] + head_r * 0.05, neck_end[2] + head_r * 1.1, 0.006, 0.004),
                    (sign * 0.016, neck_end[1], neck_end[2] + head_r * 0.45, 0.007, 0.0045),
                    (sign * 0.014, neck_end[1] - head_r * 0.05, neck_end[2] - head_r * 0.15, 0.004, 0.003),
                ],
                "stripe", "eye_stripe", rough=0.5, k=16,
            )
    if "bustle" in feats:
        y, z0 = prof["y"], prof["z0"]
        bird.feather("bustle_l", "rump", (-0.02, y, z0), (-0.04, y - 0.16, z0 + 0.05), 0.03, 0.005, "body", arch=-0.03)
        bird.feather("bustle_r", "rump", (0.02, y, z0), (0.04, y - 0.16, z0 + 0.05), 0.03, 0.005, "body", arch=-0.03)
    if "throat" in feats:
        bird.add(
            "throat_spot", "cranium",
            [
                (0.0, by - head_r * 0.15, bz - head_r * 0.2, 0.012, 0.016),
                (0.0, by - head_r * 0.28, bz + head_r * 0.05, 0.016, 0.022),
                (0.0, by - head_r * 0.36, bz + head_r * 0.25, 0.008, 0.010),
            ],
            "throat", "throat", rough=0.42, k=16,
        )


def sculpt_bird(spec, length):
    prof = PROFILES[spec["plan"]]
    bird = Sculpt(spec["colors"], length)
    bird.axial(prof["y"], prof["z0"], prof["z1"], prof["rx"], prof["ry"])
    tail_n = 9 if "lace_tail" in prof["features"] else 7
    bird.tail((0.0, prof["y"] + 0.02, prof["z0"] - 0.06), 0.16, 0.055, count=tail_n, chord=0.022 if tail_n > 7 else 0.03)
    neck_end = prof["neck"]
    neck_parent = bird.neck(
        s_points((0.0, prof["y"] + prof["rx"] * 0.15, prof["z1"] - 0.02), neck_end, prof["bow_y"], prof["bow_z"]),
        prof["nr"][0], prof["nr"][1], "neck",
    )
    beak = bird.head(neck_parent, neck_end, prof["head"])
    if "ibis_bill" in prof["features"]:
        bird.ibis_bill(beak)
        bird.add(
            "bare_face", "cranium",
            [
                (0.0, beak[1] - 0.01, beak[2] - 0.02, 0.014, 0.02),
                (0.0, beak[1] - 0.045, beak[2] + 0.01, 0.02, 0.028),
                (0.0, beak[1] - 0.08, beak[2] + 0.03, 0.012, 0.016),
            ],
            (0.70, 0.16, 0.14), "bare_skin", rough=0.42, k=16,
        )
    else:
        hook = 0.045 if "hook" in prof["features"] else 0.0
        bird.bill(beak, prof["bill"][0], prof["bill"][1], prof["bill"][2], hook=hook)
    _features(bird, prof, beak, neck_end, prof["head"])
    bird.wings(
        (prof["ry"] * 0.85, prof["y"] + prof["rx"] * 0.15, prof["z1"] * 0.45),
        prof["reach"], curl=prof["curl"], open_span=prof["open_span"],
        style=prof.get("wing_style", "folded"),
        half_span=prof.get("half_span", 0.0),
    )
    bird.legs(prof["hip"], prof["knee"], prof["ankle"], prof["leg_r"], prof["toe"], web=prof["web"], claws=prof["claws"])
    return bird.parts


def sculpt_penguin(colors, length):
    bird = Sculpt(colors, length)
    bird.add(
        "pelvis", None,
        [
            (0.0, 0.16, -0.06, 0.055, 0.048),
            (0.0, 0.28, -0.02, 0.105, 0.092),
            (0.0, 0.40, 0.005, 0.150, 0.128),
            (0.0, 0.52, 0.018, 0.172, 0.146),
            (0.0, 0.64, 0.022, 0.158, 0.134),
            (0.0, 0.74, 0.020, 0.122, 0.108),
            (0.0, 0.82, 0.016, 0.086, 0.078),
            (0.0, 0.88, 0.012, 0.058, 0.052),
        ],
        "body", "trunk", rough=0.48, k=20,
    )
    # Flush white blaze. Narrow in X and only a few millimetres proud of the egg, not a yellow slab.
    bird.add(
        "breast", "pelvis",
        [
            (0.0, 0.30, 0.085, 0.058, 0.040),
            (0.0, 0.46, 0.125, 0.088, 0.058),
            (0.0, 0.62, 0.110, 0.074, 0.050),
            (0.0, 0.76, 0.065, 0.040, 0.026),
        ],
        "belly", "breast", rough=0.42, k=18,
    )
    bird.add(
        "rump", "pelvis",
        [
            (0.0, 0.30, -0.02, 0.06, 0.05),
            (0.0, 0.24, -0.06, 0.04, 0.034),
            (0.0, 0.18, -0.09, 0.024, 0.02),
        ],
        "body", "rump", rough=0.5, k=16,
    )
    bird.tail((0.0, 0.22, -0.08), 0.09, 0.05, color="body", count=5, lift=0.02, chord=0.022)
    neck_end = (0.0, 0.96, 0.07)
    parent = bird.neck(s_points((0.0, 0.80, 0.02), neck_end, 0.008, 0.0), 0.062, 0.044, "body")
    beak = bird.head(parent, neck_end, 0.062, "head")
    bird.bill(beak, 0.095, 0.028, 0.008)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        bird.add(
            f"cheek_{side}", "cranium",
            [
                (sign * 0.028, 0.93, 0.06, 0.022, 0.016),
                (sign * 0.042, 0.935, 0.08, 0.028, 0.018),
                (sign * 0.030, 0.92, 0.10, 0.012, 0.009),
            ],
            "belly", "cheek", rough=0.4, k=16,
        )
        # Paddle in the parasagittal plane: wide along Z, thin along X, hung outside the egg, tapered at the tip.
        bird.add(
            f"flipper_{side}", "pelvis",
            [
                (sign * 0.145, 0.66, 0.008, 0.046, 0.014),
                (sign * 0.24, 0.54, -0.004, 0.070, 0.007),
                (sign * 0.28, 0.40, -0.02, 0.052, 0.006),
                (sign * 0.22, 0.24, -0.035, 0.018, 0.004),
            ],
            "flipper", "flipper", rough=0.4, k=18,
        )
    for i in range(6):
        u = i / 5.0
        sign = -1.0 if i % 2 == 0 else 1.0
        bird.feather(
            f"dorsal_{i:02d}", "pelvis",
            (sign * (0.125 - 0.015 * u), 0.62 - 0.10 * u, 0.006),
            (sign * 0.055, 0.52 - 0.22 * u, -0.06 - 0.02 * u),
            0.040, 0.006, "body", arch=0.008,
        )
    for i in range(6):
        u = i / 5.0
        sign = 1.0 if i % 2 == 0 else -1.0
        bird.feather(
            f"flank_{i:02d}", "pelvis",
            (sign * 0.11, 0.64 - 0.24 * u, 0.01),
            (sign * 0.15, 0.48 - 0.24 * u, -0.07),
            0.022, 0.0035, "body", arch=0.006,
        )
    bird.legs((0.07, 0.30, 0.02), (0.065, 0.15, 0.03), (0.055, 0.07, 0.02), 0.02, 0.09, web=True, claws=False)
    return bird.parts


PROFILES = {
    "swan": dict(y=0.40, z0=-0.32, z1=0.20, rx=0.115, ry=0.130, neck=(0.0, 0.90, 0.64), bow_y=-0.14, bow_z=0.045, nr=(0.036, 0.022), head=0.044, bill=(0.18, 0.016, 0.04), reach=0.52, hip=(0.075, 0.32, 0.02), knee=(0.08, 0.17, 0.045), ankle=(0.065, 0.075, 0.03), leg_r=0.016, toe=0.065, web=True, claws=False, curl=0.18, open_span=0.02, wing_style="tertial", features=("band",)),
    "wood_duck": dict(y=0.36, z0=-0.26, z1=0.18, rx=0.100, ry=0.115, neck=(0.0, 0.58, 0.40), bow_y=0.02, bow_z=0.01, nr=(0.034, 0.026), head=0.046, bill=(0.11, 0.014, 0.008), reach=0.42, hip=(0.07, 0.28, 0.02), knee=(0.072, 0.15, 0.03), ankle=(0.06, 0.07, 0.02), leg_r=0.014, toe=0.05, web=True, claws=False, curl=0.04, open_span=0.0, features=("mane",)),
    "pacific_duck": dict(y=0.34, z0=-0.28, z1=0.18, rx=0.098, ry=0.112, neck=(0.0, 0.54, 0.40), bow_y=0.015, bow_z=0.008, nr=(0.032, 0.024), head=0.042, bill=(0.12, 0.013, 0.006), reach=0.44, hip=(0.068, 0.26, 0.02), knee=(0.07, 0.14, 0.03), ankle=(0.058, 0.065, 0.02), leg_r=0.013, toe=0.048, web=True, claws=False, curl=0.03, open_span=0.0, features=("stripes",)),
    "lapwing": dict(y=0.52, z0=-0.24, z1=0.16, rx=0.085, ry=0.100, neck=(0.0, 0.78, 0.40), bow_y=0.02, bow_z=0.01, nr=(0.026, 0.020), head=0.036, bill=(0.11, 0.010, 0.004), reach=0.40, hip=(0.055, 0.46, 0.01), knee=(0.05, 0.24, 0.02), ankle=(0.045, 0.08, 0.015), leg_r=0.010, toe=0.05, web=False, claws=False, curl=0.02, open_span=0.0, features=("wattles",)),
    "pelican": dict(y=0.32, z0=-0.28, z1=0.16, rx=0.125, ry=0.145, neck=(0.0, 0.58, 0.40), bow_y=-0.06, bow_z=0.03, nr=(0.042, 0.028), head=0.042, bill=(0.25, 0.022, 0.012), reach=0.55, hip=(0.08, 0.26, 0.02), knee=(0.078, 0.14, 0.03), ankle=(0.065, 0.065, 0.02), leg_r=0.016, toe=0.055, web=True, claws=False, curl=0.02, open_span=0.04, features=("pouch",)),
    "ibis": dict(y=0.46, z0=-0.24, z1=0.14, rx=0.090, ry=0.105, neck=(0.0, 0.66, 0.36), bow_y=0.03, bow_z=0.02, nr=(0.022, 0.016), head=0.028, bill=(0.0, 0.0, 0.0), reach=0.42, hip=(0.05, 0.40, 0.0), knee=(0.048, 0.22, 0.02), ankle=(0.04, 0.07, 0.015), leg_r=0.009, toe=0.045, web=False, claws=False, curl=0.05, open_span=0.0, features=("ibis_bill", "lace_tail")),
    "brolga": dict(y=0.52, z0=-0.16, z1=0.12, rx=0.075, ry=0.085, neck=(0.0, 0.97, 0.18), bow_y=0.015, bow_z=0.012, nr=(0.020, 0.014), head=0.030, bill=(0.09, 0.010, 0.006), reach=0.46, hip=(0.045, 0.48, 0.0), knee=(0.042, 0.26, 0.015), ankle=(0.038, 0.08, 0.01), leg_r=0.010, toe=0.040, web=False, claws=False, curl=0.08, open_span=0.0, features=("bustle",)),
    "spoonbill": dict(y=0.44, z0=-0.22, z1=0.14, rx=0.082, ry=0.096, neck=(0.0, 0.62, 0.38), bow_y=0.025, bow_z=0.018, nr=(0.020, 0.015), head=0.030, bill=(0.22, 0.010, 0.008), reach=0.42, hip=(0.048, 0.38, 0.0), knee=(0.046, 0.20, 0.018), ankle=(0.04, 0.07, 0.012), leg_r=0.009, toe=0.042, web=True, claws=False, curl=0.04, open_span=0.0, features=("spoon", "plumes", "face")),
    "osprey": dict(y=0.40, z0=-0.26, z1=0.16, rx=0.095, ry=0.110, neck=(0.0, 0.58, 0.36), bow_y=0.02, bow_z=0.0, nr=(0.030, 0.022), head=0.038, bill=(0.10, 0.012, 0.01), reach=0.58, hip=(0.06, 0.32, 0.0), knee=(0.058, 0.17, 0.02), ankle=(0.05, 0.07, 0.015), leg_r=0.012, toe=0.042, web=False, claws=True, curl=0.02, open_span=0.28, wing_style="soaring", half_span=1.333, features=("hook", "stripe")),
    "kingfisher": dict(y=0.48, z0=-0.20, z1=0.18, rx=0.090, ry=0.078, neck=(0.0, 0.64, 0.36), bow_y=0.01, bow_z=0.0, nr=(0.042, 0.034), head=0.058, bill=(0.24, 0.016, 0.008), reach=0.32, hip=(0.055, 0.36, 0.0), knee=(0.05, 0.18, 0.02), ankle=(0.045, 0.08, 0.015), leg_r=0.012, toe=0.045, web=False, claws=False, curl=0.02, open_span=0.0, features=("throat",)),
}


def realize(spec, length):
    if spec["plan"] == "penguin":
        parts = sculpt_penguin(spec["colors"], length)
    else:
        parts = sculpt_bird(spec, length)
    estimate = tri_estimate(parts)
    if estimate < 12000 or estimate > 18500:
        raise RuntimeError(f"{spec['slug']} estimated triangles {estimate} are outside 12000..18500")
    for part in parts:
        for ring in part[3]:
            if len(ring) < 16:
                raise RuntimeError(f"{spec['slug']} {part[0]} ring has {len(ring)} vertices")
    return parts


def assert_planted(slug, parts):
    scored = sorted((part_bounds(part)[2], part[0]) for part in parts)
    floor = scored[0][0]
    planted = [name for y, name in scored if y <= floor + 0.002]
    if not any(any(token in name for token in FOOT_TOKENS) for name in planted):
        raise RuntimeError(f"{slug} ground contact is {planted}, not a foot; lowest {scored[:8]}")
    if floor > 0.004:
        raise RuntimeError(f"{slug} floats at y={floor}")


def validate_parts(spec, parts):
    keys = [part[0] for part in parts]
    if len(keys) != len(set(keys)):
        raise RuntimeError(f"{spec['slug']} duplicate part keys")
    index = {key: i for i, key in enumerate(keys)}
    for part in parts:
        parent = part[1]
        if parent is None:
            continue
        if parent not in index:
            raise RuntimeError(f"{spec['slug']} {part[0]} missing parent {parent}")
        if index[parent] >= index[part[0]]:
            raise RuntimeError(f"{spec['slug']} parent {parent} is not before {part[0]}")
    cervical = [key for key in keys if key.startswith("cervical_")]
    if len(cervical) < spec["min_cervical"]:
        raise RuntimeError(f"{spec['slug']} cervical count {len(cervical)}")
    for required in spec["must_have"]:
        if required not in index:
            raise RuntimeError(f"{spec['slug']} missing {required}")
    if spec["plan"] == "ibis":
        bill = next(part for part in parts if part[0] == "bill_03")
        start_y = sum(point[1] for point in bill[3][0]) / len(bill[3][0])
        end_y = sum(point[1] for point in bill[3][-1]) / len(bill[3][-1])
        if end_y >= start_y - 0.01:
            raise RuntimeError(f"{spec['slug']} bill is not decurved")
    if spec["plan"] == "penguin":
        if any(key.startswith("primaries_") for key in keys):
            raise RuntimeError("penguin must use flippers, not flight primaries")
    for part in parts:
        if len(sections_for(part)) < 3:
            raise RuntimeError(f"{spec['slug']} {part[0]} has fewer than 3 rings")
    assert_planted(spec["slug"], parts)


def swing_for(key):
    if key.startswith("cervical"):
        return 1.05
    if any(token in key for token in ("humerus", "ulna", "secondar", "primar", "flipper")):
        return 1.15
    if any(token in key for token in ("femur", "tibio", "tarso", "toe", "hallux", "claw")):
        return 0.85
    if any(token in key for token in ("mandible", "maxilla", "bill", "gular", "wattle")):
        return 0.6
    if "tail" in key or "bustle" in key or "tertial" in key:
        return 0.45
    return 0.2


def tube(key, parent, a, b, radius, color_key):
    return ("tube", key, parent, a, b, radius, color_key)


def box(key, parent, bounds, color_key):
    return ("box", key, parent, bounds, color_key)


def tail_fan(z_tip, y, spread=0.025, radius=0.012):
    return [
        ("tail_l", (-spread, y, z_tip), radius),
        ("tail_c", (0.0, y + 0.02, z_tip - 0.03), radius),
        ("tail_r", (spread, y, z_tip), radius),
    ]


def wing_colors(a, b, c, d):
    return {"reach": 0.5, "r": 0.02, "style": "folded", "colors": [a, b, c, d]}


def legs(hip_y, knee_y, ankle_y, radius=0.012, reach=0.04, web=False, claws=False, hip_x=0.045):
    return {
        "hip": (hip_x, hip_y, 0.0),
        "knee": (hip_x + 0.006, knee_y, 0.025),
        "ankle": (hip_x, ankle_y, 0.015),
        "r": radius,
        "reach": reach,
        "web": web,
        "claws": claws,
    }


# Fractions are multiplied by each species' handbook length (standing height for the crane and penguin).
CATALOG = [
    {
        "slug": "cygnus-atratus",
        "title": "Black Swan",
        "plan": "swan",
        "blurb": "Large black anatid with a long cervical S-neck, crimson bill and white wing panel, standing on dark webbed feet.",
        "min_cervical": 5,
        "must_have": ["bill_band", "cervical_05", "web_l", "primaries_l"],
        "hz": (520.0, 1040.0),
        "lat": -35.30,
        "lon": 149.13,
        "elev": 556.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "SNeckPreen"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.07, 0.07, 0.08),
            "belly": (0.10, 0.10, 0.11),
            "neck": (0.06, 0.06, 0.07),
            "head": (0.05, 0.05, 0.06),
            "tail": (0.08, 0.08, 0.09),
            "bill": (0.84, 0.12, 0.14),
            "bill2": (0.62, 0.10, 0.11),
            "band": (0.96, 0.96, 0.94),
            "leg": (0.62, 0.40, 0.16),
            "eye": (0.78, 0.52, 0.14),
            "wing0": (0.22, 0.16, 0.12),
            "wing1": (0.18, 0.13, 0.10),
            "wing2": (0.95, 0.94, 0.90),
            "wing3": (0.95, 0.94, 0.90),
        },
        "recipe": {
            "body": ((0.0, 0.40, -0.26), (0.0, 0.42, 0.12), 0.088),
            "belly": ((0.0, 0.345, -0.08), (0.0, 0.355, 0.10), 0.055),
            "rump": ((0.0, 0.41, -0.26), (0.0, 0.44, -0.40), 0.034),
            "tail": tail_fan(-0.52, 0.48),
            "neck": [(0.0, 0.44, 0.10), (0.0, 0.34, 0.22), (0.0, 0.42, 0.34), (0.0, 0.58, 0.44), (0.0, 0.72, 0.50), (0.0, 0.82, 0.54)],
            "neck_r": 0.028,
            "head_end": (0.0, 0.855, 0.62),
            "head_r": 0.036,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.84, 0.60), (0.0, 0.79, 0.84), 0.015, "bill"),
                tube("mandible", "cranium", (0.0, 0.82, 0.60), (0.0, 0.775, 0.80), 0.011, "bill2"),
                box("bill_band", "maxilla", (-0.014, 0.014, 0.785, 0.825, 0.74, 0.80), "band"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.30, 0.16, 0.055, radius=0.013, reach=0.042, web=True),
        },
    },
    {
        "slug": "chenonetta-jubata",
        "title": "Australian Wood Duck",
        "plan": "wood_duck",
        "blurb": "Grey goose-like duck with a dark maned head, chestnut breast, and green speculum, on short webbed feet.",
        "min_cervical": 3,
        "must_have": ["mane_01", "web_l", "cervical_03"],
        "hz": (1800.0, 2400.0),
        "lat": -35.30,
        "lon": 149.10,
        "elev": 560.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "DabbleTipUp"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.52, 0.53, 0.55),
            "belly": (0.52, 0.30, 0.16),
            "neck": (0.28, 0.24, 0.20),
            "head": (0.16, 0.11, 0.08),
            "tail": (0.20, 0.18, 0.16),
            "bill": (0.62, 0.58, 0.50),
            "bill2": (0.50, 0.46, 0.40),
            "leg": (0.55, 0.40, 0.22),
            "eye": (0.12, 0.10, 0.08),
            "mane": (0.10, 0.08, 0.07),
            "wing0": (0.40, 0.40, 0.42),
            "wing1": (0.36, 0.36, 0.38),
            "wing2": (0.12, 0.38, 0.24),
            "wing3": (0.18, 0.18, 0.20),
        },
        "recipe": {
            "body": ((0.0, 0.34, -0.22), (0.0, 0.36, 0.16), 0.08),
            "belly": ((0.0, 0.30, -0.04), (0.0, 0.31, 0.14), 0.055),
            "rump": ((0.0, 0.35, -0.22), (0.0, 0.37, -0.36), 0.03),
            "tail": tail_fan(-0.46, 0.40, 0.02, 0.01),
            "neck": [(0.0, 0.38, 0.14), (0.0, 0.44, 0.22), (0.0, 0.50, 0.28), (0.0, 0.54, 0.32)],
            "neck_r": 0.03,
            "head_end": (0.0, 0.58, 0.40),
            "head_r": 0.04,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.56, 0.38), (0.0, 0.55, 0.52), 0.012, "bill"),
                tube("mandible", "cranium", (0.0, 0.545, 0.38), (0.0, 0.535, 0.50), 0.009, "bill2"),
            ],
            "extras": [
                tube("mane_01", "cranium", (0.0, 0.57, 0.34), (0.0, 0.66, 0.30), 0.012, "mane"),
                tube("mane_02", "mane_01", (0.0, 0.60, 0.32), (-0.02, 0.68, 0.28), 0.008, "mane"),
                tube("mane_03", "mane_01", (0.0, 0.60, 0.32), (0.02, 0.68, 0.28), 0.008, "mane"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.26, 0.15, 0.05, radius=0.012, reach=0.038, web=True),
        },
    },
    {
        "slug": "anas-superciliosa",
        "title": "Pacific Black Duck",
        "plan": "pacific_duck",
        "blurb": "Dark dabbling duck with cream face stripes, olive bill, and a glossy green-blue speculum, on webbed feet.",
        "min_cervical": 3,
        "must_have": ["supercilium_l", "cheek_stripe_l", "web_r"],
        "hz": (900.0, 1500.0),
        "lat": -35.28,
        "lon": 149.15,
        "elev": 558.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "DabbleTipUp"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.18, 0.13, 0.09),
            "belly": (0.78, 0.64, 0.40),
            "neck": (0.20, 0.14, 0.10),
            "head": (0.12, 0.09, 0.07),
            "tail": (0.14, 0.11, 0.09),
            "bill": (0.48, 0.44, 0.16),
            "bill2": (0.36, 0.32, 0.12),
            "leg": (0.42, 0.30, 0.16),
            "eye": (0.10, 0.08, 0.06),
            "stripe": (0.97, 0.97, 0.95),
            "wing0": (0.05, 0.52, 0.46),
            "wing1": (0.08, 0.58, 0.42),
            "wing2": (0.16, 0.70, 0.48),
            "wing3": (0.10, 0.10, 0.11),
        },
        "recipe": {
            "body": ((0.0, 0.32, -0.24), (0.0, 0.34, 0.16), 0.078),
            "belly": ((0.0, 0.28, -0.06), (0.0, 0.29, 0.14), 0.05),
            "rump": ((0.0, 0.33, -0.24), (0.0, 0.35, -0.38), 0.028),
            "tail": tail_fan(-0.48, 0.38, 0.02, 0.01),
            "neck": [(0.0, 0.36, 0.14), (0.0, 0.40, 0.22), (0.0, 0.46, 0.28), (0.0, 0.50, 0.32)],
            "neck_r": 0.028,
            "head_end": (0.0, 0.54, 0.40),
            "head_r": 0.038,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.52, 0.38), (0.0, 0.51, 0.54), 0.012, "bill"),
                tube("mandible", "cranium", (0.0, 0.505, 0.38), (0.0, 0.498, 0.52), 0.009, "bill2"),
            ],
            "extras": [
                tube("supercilium_l", "cranium", (-0.012, 0.545, 0.34), (-0.02, 0.555, 0.46), 0.006, "stripe"),
                tube("supercilium_r", "cranium", (0.012, 0.545, 0.34), (0.02, 0.555, 0.46), 0.006, "stripe"),
                tube("cheek_stripe_l", "cranium", (-0.02, 0.50, 0.34), (-0.028, 0.505, 0.46), 0.005, "stripe"),
                tube("cheek_stripe_r", "cranium", (0.02, 0.50, 0.34), (0.028, 0.505, 0.46), 0.005, "stripe"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.24, 0.14, 0.045, radius=0.011, reach=0.036, web=True),
        },
    },
    {
        "slug": "vanellus-miles",
        "title": "Masked Lapwing",
        "plan": "lapwing",
        "blurb": "Plover with a black cap, huge yellow facial wattles, brown folded wings, white underparts, and long reddish legs.",
        "min_cervical": 3,
        "must_have": ["wattle_l", "wattle_r", "toe_mid_l"],
        "hz": (1400.0, 2200.0),
        "lat": -35.32,
        "lon": 149.08,
        "elev": 570.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "SpurDisplayRun"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "WattleSwing"],
        "colors": {
            "body": (0.42, 0.32, 0.18),
            "belly": (0.94, 0.94, 0.92),
            "neck": (0.93, 0.93, 0.90),
            "head": (0.08, 0.08, 0.09),
            "tail": (0.16, 0.16, 0.15),
            "bill": (0.92, 0.74, 0.12),
            "bill2": (0.85, 0.66, 0.10),
            "wattle": (0.95, 0.78, 0.08),
            "leg": (0.62, 0.28, 0.20),
            "eye": (0.85, 0.55, 0.10),
            "wing0": (0.40, 0.30, 0.16),
            "wing1": (0.36, 0.27, 0.15),
            "wing2": (0.90, 0.90, 0.88),
            "wing3": (0.12, 0.12, 0.12),
        },
        "recipe": {
            "body": ((0.0, 0.50, -0.22), (0.0, 0.52, 0.16), 0.07),
            "belly": ((0.0, 0.45, -0.04), (0.0, 0.46, 0.14), 0.048),
            "rump": ((0.0, 0.51, -0.22), (0.0, 0.53, -0.36), 0.026),
            "tail": tail_fan(-0.46, 0.56, 0.02, 0.01),
            "neck": [(0.0, 0.54, 0.14), (0.0, 0.62, 0.22), (0.0, 0.70, 0.28), (0.0, 0.74, 0.32)],
            "neck_r": 0.022,
            "head_end": (0.0, 0.78, 0.40),
            "head_r": 0.032,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.76, 0.38), (0.0, 0.75, 0.52), 0.008, "bill"),
                tube("mandible", "cranium", (0.0, 0.745, 0.38), (0.0, 0.738, 0.50), 0.006, "bill2"),
            ],
            "extras": [
                tube("wattle_l", "cranium", (-0.02, 0.74, 0.40), (-0.035, 0.64, 0.42), 0.012, "wattle"),
                tube("wattle_r", "cranium", (0.02, 0.74, 0.40), (0.035, 0.64, 0.42), 0.012, "wattle"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.42, 0.24, 0.07, radius=0.008, reach=0.045, web=False, hip_x=0.04),
        },
    },
    {
        "slug": "pelecanus-conspicillatus",
        "title": "Australian Pelican",
        "plan": "pelican",
        "blurb": "Huge white pelican with black flight feathers, a long pale bill, and a hanging pink gular pouch over blue-grey webbed feet.",
        "min_cervical": 5,
        "must_have": ["gular_pouch", "maxilla", "web_l", "primaries_r"],
        "hz": (280.0, 460.0),
        "lat": -33.86,
        "lon": 151.21,
        "elev": 2.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "GularScoop"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["GularPouchExpand", "SyrinxInflate", "PlumageShake"],
        "colors": {
            "body": (0.94, 0.94, 0.92),
            "belly": (0.96, 0.96, 0.94),
            "neck": (0.93, 0.93, 0.91),
            "head": (0.95, 0.95, 0.93),
            "tail": (0.90, 0.90, 0.88),
            "bill": (0.93, 0.78, 0.62),
            "bill2": (0.86, 0.70, 0.55),
            "pouch": (0.90, 0.58, 0.62),
            "leg": (0.45, 0.52, 0.58),
            "eye": (0.15, 0.12, 0.10),
            "wing0": (0.94, 0.94, 0.92),
            "wing1": (0.92, 0.92, 0.90),
            "wing2": (0.16, 0.16, 0.17),
            "wing3": (0.08, 0.08, 0.09),
        },
        "recipe": {
            "body": ((0.0, 0.26, -0.20), (0.0, 0.28, 0.10), 0.07),
            "belly": ((0.0, 0.22, -0.06), (0.0, 0.23, 0.10), 0.048),
            "rump": ((0.0, 0.27, -0.20), (0.0, 0.29, -0.32), 0.03),
            "tail": tail_fan(-0.40, 0.30, 0.02, 0.012),
            "neck": [(0.0, 0.30, 0.08), (0.0, 0.26, 0.16), (0.0, 0.32, 0.24), (0.0, 0.40, 0.30), (0.0, 0.46, 0.34), (0.0, 0.50, 0.36)],
            "neck_r": 0.022,
            "head_end": (0.0, 0.52, 0.42),
            "head_r": 0.028,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.515, 0.40), (0.0, 0.49, 0.62), 0.016, "bill"),
                tube("mandible", "cranium", (0.0, 0.49, 0.40), (0.0, 0.47, 0.58), 0.012, "bill2"),
                tube("gular_upper", "mandible", (0.0, 0.48, 0.44), (0.0, 0.40, 0.50), 0.02, "pouch"),
                tube("gular_pouch", "gular_upper", (0.0, 0.40, 0.50), (0.0, 0.32, 0.46), 0.032, "pouch"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.18, 0.11, 0.04, radius=0.012, reach=0.035, web=True, hip_x=0.04),
        },
    },
    {
        "slug": "threskiornis-molucca",
        "title": "Australian White Ibis",
        "plan": "ibis",
        "blurb": "White ibis with a naked black head and neck, a long decurved black bill, black wing tips, and long dark legs.",
        "min_cervical": 5,
        "must_have": ["bill_03", "cervical_05", "primaries_l"],
        "hz": (700.0, 1100.0),
        "lat": -27.47,
        "lon": 153.03,
        "elev": 4.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "DecurvedProbeForage"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.95, 0.95, 0.93),
            "belly": (0.96, 0.96, 0.94),
            "neck": (0.08, 0.08, 0.09),
            "head": (0.06, 0.06, 0.07),
            "tail": (0.12, 0.12, 0.13),
            "bill": (0.07, 0.07, 0.08),
            "bill2": (0.10, 0.10, 0.11),
            "leg": (0.10, 0.10, 0.11),
            "eye": (0.15, 0.12, 0.10),
            "wing0": (0.94, 0.94, 0.92),
            "wing1": (0.90, 0.90, 0.88),
            "wing2": (0.18, 0.18, 0.19),
            "wing3": (0.06, 0.06, 0.07),
        },
        "recipe": {
            "body": ((0.0, 0.42, -0.20), (0.0, 0.44, 0.10), 0.07),
            "belly": ((0.0, 0.38, -0.04), (0.0, 0.39, 0.10), 0.046),
            "rump": ((0.0, 0.43, -0.20), (0.0, 0.45, -0.34), 0.026),
            "tail": tail_fan(-0.44, 0.48, 0.018, 0.01),
            "neck": [(0.0, 0.46, 0.08), (0.0, 0.52, 0.14), (0.0, 0.58, 0.20), (0.0, 0.62, 0.26), (0.0, 0.60, 0.30), (0.0, 0.58, 0.33)],
            "neck_r": 0.016,
            "head_end": (0.0, 0.57, 0.38),
            "head_r": 0.022,
            "bill": [
                tube("bill_01", "cranium", (0.0, 0.56, 0.37), (0.0, 0.54, 0.48), 0.009, "bill"),
                tube("bill_02", "bill_01", (0.0, 0.54, 0.48), (0.0, 0.46, 0.54), 0.007, "bill"),
                tube("bill_03", "bill_02", (0.0, 0.46, 0.54), (0.0, 0.36, 0.50), 0.005, "bill"),
                tube("mandible", "cranium", (0.0, 0.545, 0.37), (0.0, 0.50, 0.48), 0.006, "bill2"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.36, 0.20, 0.06, radius=0.007, reach=0.04, web=False, hip_x=0.035),
        },
    },
    {
        "slug": "antigone-rubicunda",
        "title": "Brolga",
        "plan": "brolga",
        "blurb": "Tall grey crane with a red bare head, very long dark legs, a bustle of tertials, and a trumpet-dance neck.",
        "min_cervical": 5,
        "must_have": ["bustle_l", "bustle_r", "cervical_05", "toe_mid_l"],
        "hz": (180.0, 360.0),
        "lat": -19.26,
        "lon": 146.82,
        "elev": 12.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "BrolgaTrumpetDance"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.62, 0.63, 0.64),
            "belly": (0.70, 0.70, 0.68),
            "neck": (0.58, 0.59, 0.60),
            "head": (0.78, 0.20, 0.16),
            "tail": (0.55, 0.56, 0.57),
            "bill": (0.55, 0.58, 0.52),
            "bill2": (0.42, 0.46, 0.42),
            "leg": (0.16, 0.16, 0.17),
            "eye": (0.85, 0.55, 0.15),
            "wing0": (0.60, 0.61, 0.62),
            "wing1": (0.56, 0.57, 0.58),
            "wing2": (0.48, 0.49, 0.50),
            "wing3": (0.28, 0.29, 0.30),
        },
        "recipe": {
            "body": ((0.0, 0.48, -0.14), (0.0, 0.50, 0.10), 0.055),
            "belly": ((0.0, 0.45, -0.04), (0.0, 0.46, 0.08), 0.038),
            "rump": ((0.0, 0.49, -0.14), (0.0, 0.50, -0.26), 0.028),
            "tail": tail_fan(-0.34, 0.52, 0.016, 0.008),
            "neck": [(0.0, 0.52, 0.08), (0.0, 0.62, 0.09), (0.0, 0.72, 0.09), (0.0, 0.82, 0.10), (0.0, 0.90, 0.10), (0.0, 0.94, 0.11)],
            "neck_r": 0.014,
            "head_end": (0.0, 0.97, 0.15),
            "head_r": 0.026,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.955, 0.15), (0.0, 0.945, 0.24), 0.008, "bill"),
                tube("mandible", "cranium", (0.0, 0.94, 0.15), (0.0, 0.932, 0.22), 0.006, "bill2"),
            ],
            "extras": [
                tube("bustle_l", "rump", (-0.02, 0.50, -0.18), (-0.03, 0.32, -0.10), 0.012, "body"),
                tube("bustle_r", "rump", (0.02, 0.50, -0.18), (0.03, 0.32, -0.10), 0.012, "body"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.44, 0.30, 0.08, radius=0.007, reach=0.03, web=False, hip_x=0.03),
        },
    },
    {
        "slug": "platalea-regia",
        "title": "Royal Spoonbill",
        "plan": "spoonbill",
        "blurb": "White spoonbill with a long black bill ending in a flat spatula, a yellow breast wash, and long black legs.",
        "min_cervical": 5,
        "must_have": ["bill_spoon", "cervical_05", "toe_mid_r"],
        "hz": (500.0, 820.0),
        "lat": -35.30,
        "lon": 149.13,
        "elev": 556.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "SpatulateSweepForage"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.96, 0.96, 0.94),
            "belly": (0.90, 0.78, 0.28),
            "neck": (0.95, 0.95, 0.93),
            "head": (0.96, 0.96, 0.94),
            "tail": (0.94, 0.94, 0.92),
            "bill": (0.08, 0.08, 0.09),
            "bill2": (0.12, 0.12, 0.13),
            "face": (0.70, 0.16, 0.14),
            "leg": (0.10, 0.10, 0.11),
            "eye": (0.70, 0.15, 0.12),
            "wing0": (0.95, 0.95, 0.93),
            "wing1": (0.93, 0.93, 0.91),
            "wing2": (0.90, 0.90, 0.88),
            "wing3": (0.20, 0.20, 0.21),
        },
        "recipe": {
            "body": ((0.0, 0.40, -0.18), (0.0, 0.42, 0.10), 0.065),
            "belly": ((0.0, 0.36, -0.02), (0.0, 0.37, 0.10), 0.042),
            "rump": ((0.0, 0.41, -0.18), (0.0, 0.43, -0.32), 0.024),
            "tail": tail_fan(-0.42, 0.46, 0.016, 0.009),
            "neck": [(0.0, 0.44, 0.08), (0.0, 0.50, 0.14), (0.0, 0.56, 0.20), (0.0, 0.60, 0.26), (0.0, 0.58, 0.30), (0.0, 0.56, 0.33)],
            "neck_r": 0.015,
            "head_end": (0.0, 0.55, 0.38),
            "head_r": 0.024,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.545, 0.37), (0.0, 0.52, 0.58), 0.007, "bill"),
                tube("mandible", "cranium", (0.0, 0.53, 0.37), (0.0, 0.51, 0.56), 0.005, "bill2"),
                box("bill_spoon", "maxilla", (-0.055, 0.055, 0.50, 0.535, 0.55, 0.64), "bill"),
            ],
            "extras": [
                box("face_patch", "cranium", (-0.012, 0.012, 0.555, 0.575, 0.36, 0.40), "face"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.34, 0.18, 0.055, radius=0.0065, reach=0.038, web=True, hip_x=0.032),
        },
    },
    {
        "slug": "pandion-cristatus",
        "title": "Eastern Osprey",
        "plan": "osprey",
        "blurb": "Fish-hawk with a white crown, dark eye-stripe, brown back, hooked bill, and yellow talons.",
        "min_cervical": 3,
        "must_have": ["eye_stripe_l", "bill_hook", "claw_mid_l"],
        "hz": (2200.0, 3200.0),
        "lat": -16.92,
        "lon": 145.78,
        "elev": 6.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "HoverFishStrike"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.34, 0.24, 0.14),
            "belly": (0.94, 0.94, 0.90),
            "neck": (0.92, 0.92, 0.88),
            "head": (0.95, 0.95, 0.92),
            "tail": (0.30, 0.28, 0.24),
            "bill": (0.10, 0.10, 0.11),
            "bill2": (0.18, 0.18, 0.16),
            "stripe": (0.12, 0.10, 0.09),
            "leg": (0.82, 0.64, 0.18),
            "eye": (0.90, 0.70, 0.12),
            "wing0": (0.32, 0.22, 0.13),
            "wing1": (0.28, 0.20, 0.12),
            "wing2": (0.90, 0.88, 0.84),
            "wing3": (0.16, 0.14, 0.12),
        },
        "recipe": {
            "body": ((0.0, 0.36, -0.22), (0.0, 0.38, 0.14), 0.075),
            "belly": ((0.0, 0.32, -0.04), (0.0, 0.33, 0.12), 0.05),
            "rump": ((0.0, 0.37, -0.22), (0.0, 0.39, -0.36), 0.028),
            "tail": tail_fan(-0.48, 0.40, 0.03, 0.012),
            "neck": [(0.0, 0.40, 0.12), (0.0, 0.46, 0.18), (0.0, 0.50, 0.24), (0.0, 0.52, 0.28)],
            "neck_r": 0.024,
            "head_end": (0.0, 0.54, 0.34),
            "head_r": 0.032,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.53, 0.33), (0.0, 0.52, 0.44), 0.008, "bill"),
                tube("bill_hook", "maxilla", (0.0, 0.52, 0.44), (0.0, 0.47, 0.43), 0.006, "bill"),
                tube("mandible", "cranium", (0.0, 0.51, 0.33), (0.0, 0.505, 0.42), 0.006, "bill2"),
            ],
            "extras": [
                tube("eye_stripe_l", "cranium", (-0.01, 0.52, 0.36), (-0.02, 0.50, 0.24), 0.006, "stripe"),
                tube("eye_stripe_r", "cranium", (0.01, 0.52, 0.36), (0.02, 0.50, 0.24), 0.006, "stripe"),
            ],
            "wing": {**wing_colors("wing0", "wing1", "wing2", "wing3"), "reach": 0.62, "style": "open"},
            "legs": legs(0.28, 0.16, 0.05, radius=0.009, reach=0.03, web=False, claws=True, hip_x=0.04),
        },
    },
    {
        "slug": "ceyx-azureus",
        "title": "Azure Kingfisher",
        "plan": "kingfisher",
        "blurb": "Tiny creek kingfisher with azure upperparts, orange underparts, a white throat spot, and a long dagger bill.",
        "min_cervical": 3,
        "must_have": ["throat_spot", "maxilla", "toe_mid_l"],
        "hz": (4600.0, 6200.0),
        "lat": -28.54,
        "lon": 153.55,
        "elev": 8.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "WaterRunTakeoff", "FlightGlide", "JettyOrBankPerch", "CreekDivePlunge"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "NeckCurveFlex"],
        "colors": {
            "body": (0.08, 0.32, 0.74),
            "belly": (0.90, 0.42, 0.12),
            "neck": (0.10, 0.34, 0.70),
            "head": (0.06, 0.28, 0.68),
            "tail": (0.08, 0.30, 0.62),
            "bill": (0.08, 0.08, 0.09),
            "bill2": (0.16, 0.12, 0.10),
            "throat": (0.96, 0.94, 0.90),
            "leg": (0.72, 0.22, 0.16),
            "eye": (0.08, 0.08, 0.08),
            "wing0": (0.10, 0.36, 0.78),
            "wing1": (0.08, 0.30, 0.70),
            "wing2": (0.12, 0.42, 0.82),
            "wing3": (0.05, 0.22, 0.55),
        },
        "recipe": {
            "body": ((0.0, 0.42, -0.20), (0.0, 0.46, 0.16), 0.09),
            "belly": ((0.0, 0.38, -0.04), (0.0, 0.40, 0.16), 0.06),
            "rump": ((0.0, 0.44, -0.20), (0.0, 0.46, -0.36), 0.03),
            "tail": tail_fan(-0.48, 0.48, 0.02, 0.012),
            "neck": [(0.0, 0.48, 0.14), (0.0, 0.54, 0.22), (0.0, 0.58, 0.28), (0.0, 0.60, 0.32)],
            "neck_r": 0.035,
            "head_end": (0.0, 0.62, 0.42),
            "head_r": 0.055,
            "bill": [
                tube("maxilla", "cranium", (0.0, 0.60, 0.42), (0.0, 0.59, 0.72), 0.012, "bill"),
                tube("mandible", "cranium", (0.0, 0.585, 0.42), (0.0, 0.578, 0.68), 0.009, "bill2"),
            ],
            "extras": [
                box("throat_spot", "cranium", (-0.02, 0.02, 0.54, 0.58, 0.36, 0.44), "throat"),
            ],
            "wing": wing_colors("wing0", "wing1", "wing2", "wing3"),
            "legs": legs(0.32, 0.18, 0.06, radius=0.012, reach=0.04, web=False, hip_x=0.05),
        },
    },
    {
        "slug": "eudyptula-minor",
        "title": "Little Penguin",
        "plan": "penguin",
        "blurb": "Upright little penguin with slate-blue back, white belly and cheeks, short flippers, and pink webbed feet.",
        "min_cervical": 3,
        "must_have": ["flipper_l", "flipper_r", "web_l", "cheek_l"],
        "hz": (800.0, 1200.0),
        "lat": -38.51,
        "lon": 145.15,
        "elev": 4.0,
        "clips": ["WaterSurfaceSwimPaddle", "ShallowWadeSweepForage", "LawnGrazeWaddle", "PenguinFlipperSwimAndWaddle", "JettyOrBankPerch", "WaterRunTakeoff"],
        "triggers": ["trigger_lake_surface_glide", "trigger_showground_oval_forage", "trigger_jetty_perch", "trigger_kingfisher_creek_dive", "trigger_inspect_specimen"],
        "morphs": ["SyrinxInflate", "PlumageShake", "FlipperTuck"],
        "colors": {
            "body": (0.22, 0.32, 0.46),
            "belly": (0.96, 0.96, 0.93),
            "head": (0.18, 0.26, 0.38),
            "bill": (0.78, 0.16, 0.20),
            "leg": (0.98, 0.52, 0.22),
            "eye": (0.08, 0.08, 0.09),
            "flipper": (0.22, 0.30, 0.40),
        },
        "recipe": {},
    },
]


def reference_length(spec, trait):
    dims = trait["dimensions_si"]
    if spec["plan"] in {"brolga", "penguin"}:
        return float(dims.get("standing_height_m") or dims["primary_extent_m"])
    return float(dims.get("adult_body_length_m") or dims.get("primary_extent_m"))


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    dims = trait["dimensions_si"]
    length = reference_length(spec, trait)
    span = float(dims.get("wingspan_m") or length * 1.6)
    mass = float(dims["adult_mass_kg"])
    parts = realize(spec, length)
    parts = lift_to_ground(parts)
    validate_parts(spec, parts)
    names = trait["identifiers"]["ala_namematching"]
    index = {part[0]: i for i, part in enumerate(parts)}
    share = max(mass / max(len(parts), 1), 1e-6)
    joints = []
    for part in parts:
        key = part[0]
        parent = part[1]
        joints.append((key, None if parent is None else index[parent], swing_for(key), bone_len(part), share))
    foot_l = centroid(next(part for part in parts if part[0] == "toe_mid_l"))
    foot_r = centroid(next(part for part in parts if part[0] == "toe_mid_r"))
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
        "span_m": span,
        "tint": spec["colors"]["body"],
        "seed": 21000 + sum(ord(ch) for ch in spec["slug"]),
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
        "buoyancy": 0.97 if spec["plan"] == "penguin" else 0.62,
    }


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.02, aabb_max[2] - aabb_min[2])
    width = max(0.02, aabb_max[0] - aabb_min[0])
    height = max(0.02, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        f"// TW-21 biosphere waterbird. plan={model['plan']}. Basal toe or web contact y=0. +Y up, +Z forward.",
        "// Articulated loft: pelvis, cervical S-neck (>=3 rings per segment), bill, folded or flipper wings, webbed or wading legs.",
        f"// Buoyancy specific_gravity={n(model['buoyancy'])} for amphibious waterline displacement.",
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
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.32, relief: 0.0020,",
        "    bands: [8, 3], band_strength: 0.34, roughness: 0.55, metallic: 0.020000",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.560000, metallic: 0.020000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
    lines.append(f"let bird_joints = [{','.join(joint_bits)}];")
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        "source: pbr_base, joints: bird_joints});"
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
    falloff = max(0.004, model["body_m"] * 0.18)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#pelvis", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.0002, model["body_m"] * 0.015)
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
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#pelvis", context_iri: "{entity}",',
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
            'capability_iri:"https://ecopunk.org/ontology/biosphere#WaterbirdAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        "        length_m: [0.050000, 6.000000],",
        "        width_m: [0.020000, 6.000000],",
        "        height_m: [0.020000, 4.000000],",
        "        mass_kg: [0.001000, 40.000000]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_rest.mesh, mass_kg: {n(max(model['mass'] * 0.85, 0.01))} }},",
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
        'let gtop_frame = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 2200, max_error: 0.08 });',
        'let gtop_pbr = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: gtop_frame, entity_iri: "{entity}#gtop_proxy", topology: true, spatial_index: true',
        "});",
        'let gtop_skl = capability.invoke("hypermedia.kinetics.compile_skl2_rig", { source: gtop_pbr, joints: bird_joints });',
        'let gtop_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: gtop_skl.container_10d, rig: gtop_skl.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#pelvis", context_iri: "{entity}"',
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: gtop_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#socket_foot_plant_socket_bill_forage_socket_jetty_perch_socket_gaze",',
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
    fr = model["foot_r"]
    blend_points = []
    corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
    for (x_pos, y_pos), clip in zip(corners, model["clips"]):
        blend_points.append(f'{{ x: {n(x_pos)}, y: {n(y_pos)}, clip_id: "{clip}" }}')
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.15)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(scale * 0.2)}, inv_mass: 0.0 }},',
        f'        {{ id: "hull", position: [0.0, {n(height * 0.45)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.02, width * 0.25))}, inv_mass: {n(1.0 / max(model["mass"], 0.05))} }}',
        "    ],",
        "    area_override: { bounds_min: [-3.0, -0.5, -3.0], bounds_max: [3.0, 3.0, 3.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.35, wind: [0.4, 0.0, 0.1] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.45",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.45, value: [0.0, {n(min(0.25, scale * 0.08))}, 0.0] }},",
        "        { time: 1.1, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.1, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(max(0.05, height * 0.35))}, 0.0], target: [{n(fl[0])}, 0.0, {n(fl[2])}], pole: [0.0, {n(max(0.08, height * 0.5))}, 0.05],",
        f"    upper_length: {n(max(0.02, height * 0.22))}, lower_length: {n(max(0.02, height * 0.2))}",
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
        f"    origin: [{n(-scale * 0.5)}, 0.0, {n(-scale * 0.5)}], voxel_size: {n(max(0.02, scale * 0.25))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(height * 0.55)}, 0.0], e_amplitude: [4.0, 2.5, 3.0],",
        "        wavelength_nm: 560.0, phase: 0.05, stokes: [0.08, 0.01, 0.02]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 12.0, mu_r: 1.0, conductivity_s_per_m: 0.15, model: "feather_bioelectric", label: "{slug} plumage emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.9 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 3600, amplitude: 0.14 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 2400, amplitude: 0.07 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(model["hz"][0])
        + ", q: 1.5, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.05 },",
        "        { audio: tone_high, gain: 0.32, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.04 }",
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
// Amphibious buoyancy specific_gravity {model["buoyancy"]:.2f}. Clips: {clips}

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
        mechanism_state: "jetty_or_bank_perch",
        body_plan: "{model["plan"]}",
        buoyancy_specific_gravity: {model["buoyancy"]:.2f},
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.7 * time_s);
    let gait = clamp(speed_ms / 1.2, 0.0, 1.0);
    let waterline = 0.5 + 0.5 * math.sin(two_pi * 0.35 * time_s);
    return {{
        morph_syrinx_or_breath: breath,
        clip_weight_perch: 1.0 - gait,
        clip_weight_paddle_or_wade: gait,
        buoyancy_bob: waterline,
        wind_ms: clamp(wind_ms, 0.0, 16.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 30.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        yield_or_glide: near_actor,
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
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:WaterbirdSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:WaterbirdSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["plan"]}" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:spanM "{model["span_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "toe_or_web_y_0" ;
    eco:buoyancySpecificGravity "{model["buoyancy"]}"^^xsd:decimal ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_foot_plant> ;
    eco:hasSocket <{entity}#socket_bill_forage> ;
    eco:hasSocket <{entity}#socket_jetty_perch> ;
    eco:hasSocket <{entity}#socket_gaze> .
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
        clips[clip] = {"duration_s": 1.4, "looping": True, "stride_m": round(max(0.05, model["body_m"] * 0.35), 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 30.0, "kind": "waterbird_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:FootPlant", "id": "socket_foot_plant", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:BillForage", "id": "socket_bill_forage", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:JettyPerch", "id": "socket_jetty_perch", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:GazeOrigin", "id": "socket_gaze", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-call.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.call"
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    plenum["physics_matter"]["hydrostatics"] = {
        "buoyant": True,
        "specific_gravity": model["buoyancy"],
        "waterline_fraction_of_hull": 0.55 if model["plan"] == "penguin" else 0.38,
        "displacement": "amphibious_waterbird",
    }
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size is the adult midpoint in the public trait cache (reference length {model["body_m"]} m, span {model["span_m"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Basal toe or web contact on y = 0.0 m, +Y up, +Z forward. Cervical segments, bill, wings or flippers, and legs are separate lofted parts with at least three cross-section rings so the SKL2 rig can flex them. Specific gravity {model["buoyancy"]} marks amphibious buoyancy in the matter layer.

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
    # Preview is create-only and does not emit the assembly turntable. Always refresh it from this produce.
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
        source = str((doc.get("source") or {}).get("path", ""))
        if source.endswith("-pbr.10d"):
            raise RuntimeError(f"{slug} preview sourced the flat-tint pbr twin")
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw21-{slug}-{stamp}"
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
    parser = argparse.ArgumentParser(description="Generate TW-21 Australian waterbird repositories")
    parser.add_argument("--only", default="")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    models = selected_models(args.only)
    failures = []
    for model in models:
        aabb_min, aabb_max = model_aabb(model)
        print(
            f"== {model['slug']} parts={len(model['parts'])} joints={len(model['joints'])} tris~{tri_estimate(model['parts'])} "
            f"aabb={aabb_min}..{aabb_max}",
            flush=True,
        )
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
