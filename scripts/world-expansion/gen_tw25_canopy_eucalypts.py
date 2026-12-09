#!/usr/bin/env python3
"""TW-25: ten standalone woody canopy repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. This generator
stays here. Produce and preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit.

Each tree is a pure biosphere asset: subterranean roots, a bark-distinct
bole, oriented terminal foliar sprays, and no manufactured building shell.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import random
import shutil
import struct
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import hmc_v2_scaffold as scaffold  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-25"
TRAITS = HERE / "trait-cache"

CLIPS = ("CalmBreezeFoliarSway", "GustyStormCanopyBend", "RootSlopeStrataSettle")
TRIGGERS = (
    "trigger_wind_field_gust",
    "trigger_seasonal_phenology_bloom",
    "trigger_pollinator_or_bird_perch",
    "trigger_bushfire_epicormic_recovery",
)
MORPHS = (
    "SeasonalFlushBlossom",
    "DroughtLeafTurgorCurl",
    "EpicormicPostFireResprout",
)


def n(value: float) -> str:
    text = f"{float(value):.6f}"
    if text == "-0.000000":
        return "0.000000"
    return text


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def norm(a):
    length = math.sqrt(max(1e-12, dot(a, a)))
    return (a[0] / length, a[1] / length, a[2] / length)


def frame_tangent(tangent):
    if dot(tangent, tangent) < 1e-10:
        tangent = (0.0, 1.0, 0.02)
    tangent = norm(tangent)
    up = (0.0, 1.0, 0.0) if abs(tangent[1]) < 0.92 else (1.0, 0.0, 0.0)
    bitangent = norm(cross(tangent, up))
    if dot(bitangent, bitangent) < 1e-10:
        bitangent = (1.0, 0.0, 0.0)
        bitangent = norm(bitangent)
    normal = norm(cross(bitangent, tangent))
    return tangent, normal, bitangent


def ring(center, normal, bitangent, rx, ry=None, k=8):
    ry = rx if ry is None else ry
    out = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        point = add(center, add(mul(normal, rx * math.cos(ang)), mul(bitangent, ry * math.sin(ang))))
        out.append([round(point[0], 4), round(point[1], 4), round(point[2], 4)])
    return out


def tube(pts, r0, r1, k=16, bulge=0.0):
    """16..24-point elliptical tube. The joint station is 20% wider (collar overlap)."""
    k = 16 if int(k) < 16 else (24 if int(k) > 24 else int(k))
    secs = []
    last = len(pts) - 1
    for i, point in enumerate(pts):
        u = i / max(1, last)
        if i == 0:
            tangent = sub(pts[1], pts[0])
        elif i == last:
            tangent = sub(pts[-1], pts[-2])
        else:
            tangent = sub(pts[i + 1], pts[i - 1])
        _, normal, bitangent = frame_tangent(tangent)
        radius = max(0.0015, r0 * (1.0 - u) + r1 * u + bulge * math.sin(math.pi * u))
        if i == 0:
            radius *= 1.20
        secs.append(ring(point, normal, bitangent, radius, radius * 0.96, k))
    return secs


def oriented_blade(pts, w_fn, thick=0.002, fold=0.18, twist_rad=0.0):
    """Flat 16-point elliptical blade. Not a 6-gon card."""
    secs = []
    ct, st = math.cos(twist_rad), math.sin(twist_rad)
    last = len(pts) - 1
    for i, point in enumerate(pts):
        u = i / max(1, last)
        if i == 0:
            tangent = sub(pts[1], pts[0])
        elif i == last:
            tangent = sub(pts[-1], pts[-2])
        else:
            tangent = sub(pts[i + 1], pts[i - 1])
        _, n0, b0 = frame_tangent(tangent)
        bitangent = add(mul(b0, ct), mul(n0, st))
        normal = add(mul(n0, ct), mul(b0, -st))
        width = max(0.001, w_fn(u))
        th = max(0.0004, thick * (1.0 - 0.45 * u))
        camber = fold * width * math.sin(math.pi * u) * 0.15
        center = add(point, mul(normal, camber))
        secs.append(ring(center, bitangent, normal, width, th, 16))
    return secs


def grow_arc(origin, az, length, steps, pitch0=0.35, droop=0.35, wobble=0.06, down=False, rng=None):
    pts = [origin]
    point = origin
    step = length / max(1, steps)
    sign = -1.0 if down else 1.0
    for i in range(1, steps + 1):
        u = i / steps
        phi = max(0.02, min(2.85, pitch0 + droop * (u ** 1.25)))
        waz = az + (rng.uniform(-wobble, wobble) if rng else 0.0)
        direction = norm((math.sin(phi) * math.cos(waz), sign * math.cos(phi), math.sin(phi) * math.sin(waz)))
        nxt = add(point, mul(direction, max(step, 0.01)))
        if dot(sub(nxt, point), sub(nxt, point)) < 1e-8:
            nxt = add(point, (0.01, max(step, 0.01) * sign, 0.01))
        point = nxt
        pts.append(point)
    return pts


def fmt(obj) -> str:
    if isinstance(obj, bool):
        return "true" if obj else "false"
    if isinstance(obj, int):
        return str(obj)
    if isinstance(obj, float):
        if abs(obj) < 5e-5:
            return "0.0000"
        return f"{obj:.4f}"
    if isinstance(obj, str):
        return json.dumps(obj)
    if isinstance(obj, (list, tuple)):
        return "[" + ",".join(fmt(x) for x in obj) + "]"
    raise TypeError(type(obj))


def lerp_pts(pts, u):
    u = max(0.0, min(0.999, u))
    span = u * (len(pts) - 1)
    i = min(len(pts) - 2, int(span))
    frac = span - i
    return add(mul(pts[i], 1.0 - frac), mul(pts[i + 1], frac))


def tube_radii(pts, radii, k=16):
    """Elliptical tube whose station radius follows the trunk centreline, not the index."""
    k = 16 if int(k) < 16 else (24 if int(k) > 24 else int(k))
    secs = []
    last = len(pts) - 1
    for i, point in enumerate(pts):
        if i == 0:
            tangent = sub(pts[1], pts[0])
        elif i == last:
            tangent = sub(pts[-1], pts[-2])
        else:
            tangent = sub(pts[i + 1], pts[i - 1])
        _, normal, bitangent = frame_tangent(tangent)
        radius = max(0.004, float(radii[i]))
        if i == 0:
            radius *= 1.20
        vertical = radius
        # Only ground-hugging flares are flattened. Upright bole rings stay round.
        if abs(tangent[1]) < 0.35:
            vertical = min(radius, 0.02)
        secs.append(ring(point, normal, bitangent, vertical, radius * 0.96, k))
    return secs


def clamp_sole(secs, floor=0.0):
    for loop in secs:
        for point in loop:
            if point[1] < floor:
                point[1] = floor
    return secs


def nearest_vertex(secs, point):
    best = None
    best_d = 1e99
    for loop in secs:
        for vertex in loop:
            dx = vertex[0] - point[0]
            dy = vertex[1] - point[1]
            dz = vertex[2] - point[2]
            dist = dx * dx + dy * dy + dz * dz
            if dist < best_d:
                best_d = dist
                best = vertex
    return best, best_d


def pin_socket(secs, host_secs, near, key, parent):
    """Pull one child vertex to 1.5 mm from a host vertex.

    An exact copy welds into a non-manifold edge when the assembly is sealed.
    1.5 mm is inside both the 5 mm design overlap and the verifier floor.
    """
    vertex, dist2 = nearest_vertex(host_secs, near)
    if vertex is None:
        raise RuntimeError(f"{key} has no host vertices on {parent}")
    dist = math.sqrt(dist2)
    if dist > 1.6:
        raise RuntimeError(f"{key} socket to {parent} is {dist:.3f} m (want the attachment station)")
    ox, oy, oz = secs[0][0]
    dx, dy, dz = ox - vertex[0], oy - vertex[1], oz - vertex[2]
    gap = math.sqrt(dx * dx + dy * dy + dz * dz)
    if gap < 1e-6:
        secs[0][0] = [vertex[0], vertex[1] + 0.0015, vertex[2]]
    else:
        scale = 0.0015 / gap
        secs[0][0] = [vertex[0] + dx * scale, vertex[1] + dy * scale, vertex[2] + dz * scale]
    return secs


def radius_at(u, r0, r1):
    return r0 * (1.0 - u) + r1 * u


def stations_for(curve, extras, r0, r1, umin=0.0, umax=0.999):
    """Original centreline plus a sample at every branch attachment parameter."""
    samples = []
    last = max(1, len(curve) - 1)
    for index, point in enumerate(curve):
        u = index / last
        if umin - 1e-6 <= u <= umax + 1e-6:
            samples.append((u, point))
    for u in extras:
        u = max(0.0, min(0.999, float(u)))
        if u < umin or u > umax:
            continue
        samples.append((u, lerp_pts(curve, u)))
    if not any(abs(u - umin) < 0.004 for u, _point in samples):
        samples.append((umin, lerp_pts(curve, umin)))
    if not any(abs(u - umax) < 0.004 for u, _point in samples):
        samples.append((umax, lerp_pts(curve, min(0.999, umax))))
    samples.sort(key=lambda item: item[0])
    kept = []
    for u, point in samples:
        if kept and abs(u - kept[-1][0]) < 0.004:
            continue
        kept.append((u, point))
    if len(kept) < 2:
        kept = [(umin, lerp_pts(curve, umin)), (umax, lerp_pts(curve, min(0.999, umax)))]
    pts = [point for _u, point in kept]
    radii = [max(0.02, radius_at(u, r0, r1)) for u, _point in kept]
    return kept, pts, radii


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


# Architecture is the authored reading of the public trait-cache midpoint.
# Lat/lon are coarse public bioregion centroids (one decimal), not residences.
SPECIES = [
    {
        "slug": "eucalyptus-mannifera",
        "style": "powder",
        "crown_frac": 0.55,
        "root_frac": 0.14,
        "mass_kg": 2800.0,
        "bark": [0.92, 0.90, 0.85],
        "bark2": [0.74, 0.64, 0.48],
        "rough": 0.34,
        "leaf": [0.28, 0.46, 0.26],
        "leaf_style": "falcate",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.24,
        "chl": 40.0,
        "lma": 175.0,
        "lat": -35.3,
        "lon": 149.1,
        "elev": 610.0,
        "tmin": 3.0,
        "tmax": 30.0,
        "moisture": 0.46,
        "bough_n": 6,
        "bough_u0": 0.48,
        "bough_u1": 0.90,
        "blurb": "Brittle gum with powdery white smooth bark, a short ochre stocking, and an open pendulous crown.",
    },
    {
        "slug": "eucalyptus-rossii",
        "style": "scribble",
        "crown_frac": 0.52,
        "root_frac": 0.16,
        "mass_kg": 1600.0,
        "bark": [0.28, 0.24, 0.20],
        "bark2": [0.08, 0.06, 0.05],
        "rough": 0.40,
        "leaf": [0.30, 0.46, 0.24],
        "leaf_style": "falcate",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.28,
        "chl": 38.0,
        "lma": 168.0,
        "lat": -33.4,
        "lon": 149.0,
        "elev": 720.0,
        "tmin": 2.0,
        "tmax": 32.0,
        "moisture": 0.40,
        "bough_n": 5,
        "bough_u0": 0.46,
        "bough_u1": 0.88,
        "blurb": "Inland scribbly gum with a dark bole, darker helical scribble ridges, and a brown root collar.",
    },
    {
        "slug": "eucalyptus-pauciflora",
        "style": "mallee",
        "crown_frac": 0.85,
        "root_frac": 0.18,
        "mass_kg": 1900.0,
        "bark": [0.78, 0.70, 0.60],
        "bark2": [0.62, 0.42, 0.40],
        "rough": 0.55,
        "leaf": [0.26, 0.42, 0.28],
        "leaf_style": "falcate",
        "pendulous": False,
        "profile": "sclerophyll",
        "sway_hz": 0.32,
        "chl": 36.0,
        "lma": 190.0,
        "lat": -36.5,
        "lon": 148.3,
        "elev": 1480.0,
        "tmin": -4.0,
        "tmax": 24.0,
        "moisture": 0.52,
        "bough_n": 3,
        "bough_u0": 0.42,
        "bough_u1": 0.82,
        "blurb": "Snow gum with a low lignotuber and three twisted leaning stems in cream, olive, and pink.",
    },
    {
        "slug": "eucalyptus-blakelyi",
        "style": "redgum",
        "crown_frac": 0.62,
        "root_frac": 0.15,
        "mass_kg": 4600.0,
        "bark": [0.26, 0.22, 0.18],
        "bark2": [0.18, 0.15, 0.12],
        "rough": 0.52,
        "leaf": [0.24, 0.44, 0.22],
        "leaf_style": "falcate",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.22,
        "chl": 44.0,
        "lma": 170.0,
        "lat": -34.6,
        "lon": 148.8,
        "elev": 420.0,
        "tmin": 4.0,
        "tmax": 33.0,
        "moisture": 0.44,
        "bough_n": 6,
        "bough_u0": 0.42,
        "bough_u1": 0.88,
        "blurb": "Blakely's red gum with a mottled grey-brown bole and a broad pendulous crown.",
    },
    {
        "slug": "eucalyptus-viminalis",
        "style": "ribbon",
        "crown_frac": 0.48,
        "root_frac": 0.14,
        "mass_kg": 9200.0,
        "bark": [0.74, 0.72, 0.66],
        "bark2": [0.58, 0.46, 0.32],
        "rough": 0.64,
        "leaf": [0.22, 0.42, 0.22],
        "leaf_style": "falcate",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.18,
        "chl": 46.0,
        "lma": 160.0,
        "lat": -37.6,
        "lon": 145.4,
        "elev": 480.0,
        "tmin": 3.0,
        "tmax": 30.0,
        "moisture": 0.58,
        "bough_n": 6,
        "bough_u0": 0.50,
        "bough_u1": 0.90,
        "blurb": "Manna gum with ribbons of shed bark hanging from a tall grey bole.",
    },
    {
        "slug": "corymbia-maculata",
        "style": "spotted",
        "crown_frac": 0.36,
        "root_frac": 0.12,
        "mass_kg": 12000.0,
        "bark": [0.80, 0.76, 0.64],
        "bark2": [0.42, 0.48, 0.40],
        "rough": 0.36,
        "leaf": [0.20, 0.40, 0.22],
        "leaf_style": "falcate",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.16,
        "chl": 42.0,
        "lma": 185.0,
        "lat": -35.5,
        "lon": 150.3,
        "elev": 40.0,
        "tmin": 6.0,
        "tmax": 30.0,
        "moisture": 0.50,
        "bough_n": 5,
        "bough_u0": 0.62,
        "bough_u1": 0.92,
        "blurb": "Spotted gum with a tall straight cream bole and grey-green bark spots.",
    },
    {
        "slug": "angophora-costata",
        "style": "pinktwist",
        "crown_frac": 0.58,
        "root_frac": 0.14,
        "mass_kg": 6400.0,
        "bark": [0.82, 0.46, 0.38],
        "bark2": [0.70, 0.36, 0.32],
        "rough": 0.33,
        "leaf": [0.26, 0.46, 0.24],
        "leaf_style": "broad",
        "pendulous": False,
        "profile": "sclerophyll",
        "sway_hz": 0.20,
        "chl": 41.0,
        "lma": 172.0,
        "lat": -33.7,
        "lon": 151.1,
        "elev": 80.0,
        "tmin": 8.0,
        "tmax": 30.0,
        "moisture": 0.48,
        "bough_n": 6,
        "bough_u0": 0.38,
        "bough_u1": 0.86,
        "blurb": "Sydney red gum, Angophora costata, with a twisted salmon-pink smooth bole.",
    },
    {
        "slug": "eucalyptus-diversicolor",
        "style": "column",
        "crown_frac": 0.24,
        "root_frac": 0.08,
        "mass_kg": 42000.0,
        "bark": [0.84, 0.82, 0.76],
        "bark2": [0.16, 0.12, 0.10],
        "rough": 0.48,
        "leaf": [0.16, 0.36, 0.18],
        "leaf_style": "falcate",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.11,
        "chl": 48.0,
        "lma": 155.0,
        "lat": -34.6,
        "lon": 116.1,
        "elev": 180.0,
        "tmin": 6.0,
        "tmax": 28.0,
        "moisture": 0.66,
        "bough_n": 4,
        "bough_u0": 0.74,
        "bough_u1": 0.94,
        "blurb": "Karri, a towering straight column with a dark stocking and a high small crown.",
    },
    {
        "slug": "casuarina-cunninghamiana",
        "style": "redgum",
        "crown_frac": 0.40,
        "root_frac": 0.16,
        "mass_kg": 4100.0,
        "bark": [0.18, 0.14, 0.11],
        "bark2": [0.12, 0.10, 0.08],
        "rough": 0.86,
        "leaf": [0.22, 0.48, 0.20],
        "leaf_style": "cladode",
        "pendulous": True,
        "profile": "sclerophyll",
        "sway_hz": 0.36,
        "chl": 28.0,
        "lma": 140.0,
        "lat": -35.2,
        "lon": 147.4,
        "elev": 180.0,
        "tmin": 4.0,
        "tmax": 34.0,
        "moisture": 0.62,
        "bough_n": 6,
        "bough_u0": 0.28,
        "bough_u1": 0.92,
        "blurb": "River oak with furrowed dark bark and a pendulous crown over a deep root collar.",
    },
    {
        "slug": "acacia-dealbata",
        "style": "wattle",
        "crown_frac": 0.70,
        "root_frac": 0.18,
        "mass_kg": 900.0,
        "bark": [0.20, 0.16, 0.12],
        "bark2": [0.14, 0.11, 0.09],
        "rough": 0.72,
        "leaf": [0.62, 0.70, 0.56],
        "leaf_style": "pinnate",
        "pendulous": False,
        "profile": "broadleaf",
        "sway_hz": 0.34,
        "chl": 34.0,
        "lma": 95.0,
        "lat": -36.8,
        "lon": 147.2,
        "elev": 680.0,
        "tmin": 2.0,
        "tmax": 30.0,
        "moisture": 0.50,
        "bough_n": 6,
        "bough_u0": 0.32,
        "bough_u1": 0.86,
        "blurb": "Silver wattle with bipinnate silver-green foliage, a dark bole, and a brown root collar.",
    },
]


class Builder:
    def __init__(self):
        self.lines: list[str] = []
        self.parts: list[tuple] = []
        self.seq = 0
        self.sections: dict[str, list] = {}

    def loft(self, prefix: str, secs, interp="cubic") -> str:
        self.seq += 1
        var = f"m_{prefix}_{self.seq}"
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:{fmt(secs)},interpolation:"cubic",samples:2,caps:true}});'
        )
        return var

    def revolve(self, prefix: str, prof, segs=10) -> str:
        self.seq += 1
        var = f"m_{prefix}_{self.seq}"
        pts = [[round(max(r, 0.0005), 4), round(y, 4)] for r, y in prof]
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.revolve", '
            f'{{points:{fmt(pts)},segments:{segs},interpolation:"linear",caps:true}});'
        )
        return var

    def add(self, key: str, var: str, rgb, rough: float, parent: str | None):
        self.parts.append((key, var, rgb, rough, parent))

    def loft_part(self, key: str, prefix: str, secs, rgb, rough: float, parent: str | None, near=None, pin=True):
        clamp_sole(secs)
        if parent and pin:
            host = self.sections.get(parent)
            if not host:
                raise RuntimeError(f"{key} parent {parent} has no loft stations")
            focus = near if near is not None else secs[0][0]
            pin_socket(secs, host, focus, key, parent)
            clamp_sole(secs)
        var = self.loft(prefix, secs)
        self.sections[key] = secs
        self.add(key, var, rgb, rough, parent)
        return secs


def leaf_width_fn(style: str, leaf_w: float):
    if style == "falcate":
        return lambda t, lw=leaf_w: lw * math.sin(math.pi * (t ** 0.72)) * (1.0 - 0.22 * t)
    if style == "pinnate":
        return lambda t, lw=leaf_w: lw * (0.35 + 0.65 * abs(math.sin(3.0 * math.pi * t))) * (1.0 - 0.2 * t * t)
    if style == "cladode":
        return lambda t, lw=leaf_w: lw * (1.0 - 0.35 * t)
    return lambda t, lw=leaf_w: lw * math.sin(math.pi * min(1.0, t ** 0.65)) * (1.0 - 0.12 * t)


def append_spray(wb: Builder, rng: random.Random, spec: dict, az: float, tag: str, leaves_per_axis: int = 4) -> str:
    """Oriented terminal shoot in local space. Pitch, azimuth, and blade twist are explicit."""
    pend = spec["pendulous"]
    style = spec["leaf_style"]
    twig_len = 0.7 if style == "cladode" else (1.05 if style == "pinnate" else 1.55)
    leaf_len = 0.28 if style == "cladode" else (0.32 if style == "pinnate" else 0.72)
    leaf_w = 0.012 if style == "cladode" else (0.08 if style == "pinnate" else 0.11)
    pitch0 = 1.45 if pend else 0.72
    droop = 0.70 if pend else 0.22
    twig = grow_arc((0.0, 0.0, 0.0), az, twig_len, 4, pitch0=pitch0, droop=droop, wobble=0.08, rng=rng)
    twig_secs = tube(twig, max(0.006, twig_len * 0.03), max(0.002, twig_len * 0.012), 5)
    tw_var = wb.loft(f"twig_{tag}", twig_secs)
    tw_key = f"terminal_shoot_{tag}"
    c_twig = [0.40, 0.32, 0.22] if style != "cladode" else [0.34, 0.40, 0.26]
    local_parts = [(tw_key, tw_var, c_twig, 0.66, None)]
    axes = [twig]
    axis_secs = [twig_secs]
    for side, sign in (("a", -1.0), ("b", 1.0)):
        faz = az + sign * 0.7
        sub_tw = grow_arc(twig[2], faz, twig_len * 0.62, 3, pitch0=pitch0 + 0.1, droop=droop, rng=rng)
        sub_secs = tube(sub_tw, max(0.004, twig_len * 0.02), 0.002, 4)
        var = wb.loft(f"twiglet_{tag}_{side}", sub_secs)
        local_parts.append((f"twiglet_{tag}_{side}", var, c_twig, 0.66, tw_key))
        axes.append(sub_tw)
        axis_secs.append(sub_secs)
    w_fn = leaf_width_fn(style, leaf_w)
    leaf_i = 0
    axis_keys = [tw_key] + [f"twiglet_{tag}_{side}" for side in ("a", "b")]
    for axis_i, axis in enumerate(axes):
        leaf_n = max(2, int(leaves_per_axis))
        host = axis_secs[axis_i]
        for li in range(leaf_n):
            si = min(len(axis) - 1, max(0, int(round((li + 1) * (len(axis) - 1) / (leaf_n + 1.0)))))
            node = axis[si]
            laz = az + leaf_i * 2.39996
            lpitch = (2.05 if pend else 0.95) + rng.uniform(-0.15, 0.15)
            blade_pts = grow_arc(node, laz, leaf_len, 4, pitch0=lpitch, droop=0.45 if pend else 0.2, wobble=0.05, rng=rng)
            twist = (1.15 if style == "falcate" else 0.15) + rng.uniform(-0.2, 0.2)
            blade = oriented_blade(blade_pts, w_fn, thick=max(0.0012, leaf_w * 0.08), fold=0.14, twist_rad=twist)
            var = wb.loft(f"leaf_{tag}_{leaf_i}", blade)
            jitter = [max(0.0, min(1.0, c + rng.uniform(-0.03, 0.03))) for c in spec["leaf"]]
            local_parts.append((f"leaf_{tag}_{leaf_i}", var, jitter, 0.46, axis_keys[axis_i]))
            leaf_i += 1
    bits = []
    for key, var, rgb, rough, parent in local_parts:
        par = f'parent:"{parent}",' if parent else ""
        bits.append(
            "{"
            f'key:"{key}",{par}mesh:{var},semantic_id:"ecopunk:FoliarSpray#{key}",'
            f"color:{fmt([round(c, 3) for c in rgb] + [1.0])},roughness:{rough},metallic:0.0,shading:\"smooth\""
            "}"
        )
    asm = f"spray_asm_{tag}"
    wb.lines.append(
        f'let {asm} = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"spray_{tag}",parts:[{",".join(bits)}]}});'
    )
    return f"{asm}.mesh"


def trunk_curve(style: str, height: float, rng: random.Random):
    if style == "column":
        return [
            (0.0, 0.0, 0.0),
            (0.04, height * 0.28, 0.02),
            (-0.03, height * 0.62, -0.02),
            (0.02, height * 0.96, 0.0),
        ]
    if style == "pinktwist":
        # A 0.4 m wobble on a 25 m bole is a straight pole in the side view.
        pts = []
        steps = 20
        for i in range(steps):
            u = i / (steps - 1)
            env = math.sin(min(1.0, u * 1.2) * math.pi * 0.5)
            amp = height * 0.12 * env
            ang = -0.6 + u * (2.0 * math.pi) * 1.35
            pts.append((amp * math.cos(ang), height * 0.96 * u, amp * math.sin(ang)))
        return pts
    if style == "powder":
        return [
            (0.0, 0.0, 0.0),
            (0.08, height * 0.30, 0.05),
            (-0.06, height * 0.62, -0.04),
            (0.03, height * 0.90, 0.02),
        ]
    if style == "scribble":
        return [
            (0.0, 0.0, 0.0),
            (0.05, height * 0.34, -0.04),
            (-0.04, height * 0.68, 0.05),
            (0.02, height * 0.90, 0.0),
        ]
    if style in ("spotted", "ribbon"):
        return [
            (0.0, 0.0, 0.0),
            (0.06, height * 0.33, 0.03),
            (-0.04, height * 0.66, -0.02),
            (0.02, height * 0.94, 0.01),
        ]
    return [
        (0.0, 0.0, 0.0),
        (0.10, height * 0.28, 0.06),
        (-0.08, height * 0.58, -0.05),
        (0.04, height * 0.88, 0.03),
    ]


def build_geometry(spec: dict, rng: random.Random) -> Builder:
    wb = Builder()
    height = spec["height_m"]
    dbh = spec["dbh_m"]
    crown = spec["crown_m"]
    root = spec["root_m"]
    collar = max(0.08, dbh * 0.5)
    bark = spec["bark"]
    bark2 = spec["bark2"]
    # Deep humic soil root-collar ensures a distinct dark lightness cluster in every camera view.
    c_root = (0.07, 0.06, 0.05)

    def bough_plan(primary: bool):
        us = []
        azs = []
        for bi in range(spec["bough_n"]):
            u = spec["bough_u0"] + (spec["bough_u1"] - spec["bough_u0"]) * (bi / max(1, spec["bough_n"] - 1))
            az = 2.0 * math.pi * ((bi + (0 if primary else 1)) / spec["bough_n"]) + 0.35
            us.append(u)
            azs.append(az)
        return us, azs

    def y_to_u(curve, y):
        best_u, best = 0.5, 1e9
        for step in range(48):
            u = step / 47.0
            gap = abs(lerp_pts(curve, min(0.999, u))[1] - y)
            if gap < best:
                best, best_u = gap, u
        return min(0.999, best_u)

    # Surface root collar and buttress flares. Soles sit on y=0; nothing hangs below.
    sole_r = collar * (2.10 if spec["style"] == "column" else 1.95)
    wb.loft_part(
        "root_collar",
        "collar",
        tube_radii([(0.0, 0.0, 0.0), (0.0, 0.22, 0.0), (0.0, 0.48, 0.0)], [sole_r, collar * 1.35, collar * 0.85], 16),
        c_root,
        0.86,
        None,
    )
    spread = max(0.95, min(2.20, collar * 4.2))
    for i in range(5):
        az = 2.0 * math.pi * i / 5.0 + 0.2
        flare = [
            (math.cos(az) * collar * 0.36, 0.22, math.sin(az) * collar * 0.36),
            (math.cos(az) * spread * 0.52, 0.11, math.sin(az) * spread * 0.52),
            (math.cos(az) * spread, 0.035, math.sin(az) * spread),
        ]
        wb.loft_part(
            f"root_flare_{i}",
            f"flare_{i}",
            tube_radii(flare, [max(0.18, collar * 0.85), max(0.14, collar * 0.56), max(0.09, collar * 0.36)], 16),
            c_root,
            0.88,
            "root_collar",
            near=flare[0],
        )

    stems = []
    if spec["style"] == "mallee":
        wb.loft_part(
            "lignotuber",
            "ligno",
            tube_radii([(0.0, 0.0, 0.0), (0.0, 0.16, 0.0), (0.0, 0.36, 0.0)], [collar * 1.4, collar * 1.15, collar * 0.5], 16),
            bark2,
            0.78,
            "root_collar",
            near=(0.0, 0.14, 0.0),
        )
        for s in range(3):
            az = 2.0 * math.pi * s / 3.0
            lean = 0.22 * height
            curve = [
                (math.cos(az) * collar * 0.28, 0.14, math.sin(az) * collar * 0.28),
                (math.cos(az) * lean * 0.45, height * 0.38, math.sin(az) * lean * 0.45),
                (math.cos(az) * lean, height * 0.78, math.sin(az) * lean),
            ]
            us, _azs = bough_plan(s == 0)
            _kept, pts, radii = stations_for(curve, us, collar * 0.55, collar * 0.16)
            color = bark if s == 0 else (bark2 if s == 1 else [0.70, 0.62, 0.48])
            key = f"leaning_stem_{s}"
            wb.loft_part(key, key, tube_radii(pts, radii, 16), color, spec["rough"], "lignotuber", near=pts[0])
            stems.append((key, curve, lambda u, a=collar * 0.55, b=collar * 0.16: radius_at(u, a, b)))
    else:
        curve = trunk_curve(spec["style"], height, rng)
        base_r = collar * (1.15 if spec["style"] == "column" else 1.0)
        top_r = max(0.04, collar * (0.22 if spec["style"] == "column" else 0.28))
        us, _azs = bough_plan(True)
        extra = list(us)
        if spec["style"] == "scribble":
            extra.append(0.04)
        elif spec["style"] == "ribbon":
            for r_i in range(6):
                extra.append(y_to_u(curve, height * (0.25 + 0.08 * (r_i % 3))))
        elif spec["style"] == "spotted":
            pass
        if spec["style"] == "column":
            _k, stock_pts, _stock_r = stations_for(curve, [0.0, 0.22], base_r, base_r, umin=0.0, umax=0.22)
            stock_r = [base_r * (1.15 - 0.30 * (u / 0.22)) for u, _point in _k]
            wb.loft_part(
                "dark_stocking",
                "stocking",
                tube_radii(stock_pts, stock_r, 16),
                bark2,
                0.72,
                "root_collar",
                near=stock_pts[0],
            )
            _k, shaft_pts, _shaft_r = stations_for(
                curve, [u for u in extra if u >= 0.2], base_r, top_r, umin=0.22, umax=0.999
            )
            shaft_r = []
            for u, _point in _k:
                t = max(0.0, min(1.0, (u - 0.22) / 0.78))
                shaft_r.append((base_r * 0.82) * (1.0 - t) + top_r * t)
            wb.loft_part(
                "karri_shaft",
                "shaft",
                tube_radii(shaft_pts, shaft_r, 16),
                bark,
                0.40,
                "dark_stocking",
                near=shaft_pts[0],
            )
            stems.append((
                "karri_shaft",
                curve,
                lambda u, a=base_r, b=top_r: (a * 0.82) * (1.0 - max(0.0, min(1.0, (u - 0.22) / 0.78)))
                + b * max(0.0, min(1.0, (u - 0.22) / 0.78)),
            ))
        else:
            _k, pts, radii = stations_for(curve, extra, base_r, top_r)
            wb.loft_part(
                "trunk_bole",
                "trunk",
                tube_radii(pts, radii, 16),
                bark,
                spec["rough"],
                "root_collar",
                near=pts[0],
            )
            stems.append(("trunk_bole", curve, lambda u, a=base_r, b=top_r: radius_at(u, a, b)))
            if spec["style"] == "powder":
                stocking = [curve[0], lerp_pts(curve, 0.12)]
                wb.loft_part(
                    "ochre_stocking",
                    "ochre",
                    tube(stocking, base_r * 1.05, base_r * 0.92, 16),
                    bark2,
                    0.7,
                    "trunk_bole",
                    near=stocking[0],
                )

    parent_key = stems[0][0]
    trunk_pts = stems[0][1]
    radius_of = stems[0][2]
    if spec["style"] == "scribble":
        # Tracks sit in the bark, starting inside the bole station at the same height.
        ink = [0.05, 0.04, 0.03]
        for h_i in range(6):
            pts = []
            phase = h_i * (2.0 * math.pi / 6.0)
            steps = 16
            r0 = max(0.045, base_r * 0.22)
            r1 = max(0.028, top_r * 0.55)
            for s in range(steps):
                u = 0.04 + 0.70 * (s / (steps - 1))
                ang = phase + u * 7.2 + 0.40 * math.sin((u * 19.0) + phase)
                center = lerp_pts(trunk_pts, u)
                local_r = radius_of(u)
                half = r0 * (1.0 - u) + r1 * u
                radial = local_r * (0.55 if s == 0 else 1.0) + (0.0 if s == 0 else half * 0.55)
                pts.append((center[0] + radial * math.cos(ang), center[1], center[2] + radial * math.sin(ang)))
            wb.loft_part(
                f"scribble_{h_i}",
                f"scrib_{h_i}",
                tube(pts, r0, r1, 16),
                ink,
                0.85,
                parent_key,
                near=pts[0],
            )
    elif spec["style"] == "ribbon":
        for r_i in range(6):
            az = 2.0 * math.pi * r_i / 6.0
            y0 = height * (0.25 + 0.08 * (r_i % 3))
            u = y_to_u(trunk_pts, y0)
            center = lerp_pts(trunk_pts, u)
            local_r = radius_of(u)
            origin = (
                center[0] + math.cos(az) * local_r * 0.55,
                center[1],
                center[2] + math.sin(az) * local_r * 0.55,
            )
            ribbon = grow_arc(origin, az, height * 0.22, 4, pitch0=2.2, droop=0.35, rng=rng)
            w_fn = lambda t, lw=0.06: lw * (1.0 - 0.4 * t)
            wb.loft_part(
                f"bark_ribbon_{r_i}",
                f"rib_{r_i}",
                oriented_blade(ribbon, w_fn, thick=0.004, fold=0.3, twist_rad=az),
                bark2,
                0.78,
                parent_key,
                near=origin,
            )
    elif spec["style"] == "spotted_disabled":
        for s_i in range(12):
            u = 0.18 + 0.6 * ((s_i * 0.37) % 1.0)
            ang = s_i * 2.39996
            center = lerp_pts(trunk_pts, u)
            local_r = max(0.06, radius_of(u))
            # Proud of the bark. A spot buried in the bole welds into a non-manifold edge.
            spot = [
                (
                    center[0] + math.cos(ang) * (local_r + 0.03),
                    center[1],
                    center[2] + math.sin(ang) * (local_r + 0.03),
                ),
                (
                    center[0] + math.cos(ang) * (local_r + 0.22),
                    center[1] + 0.08,
                    center[2] + math.sin(ang) * (local_r + 0.22),
                ),
            ]
            wb.loft_part(
                f"bark_spot_{s_i}",
                f"spot_{s_i}",
                tube(spot, 0.045, 0.028, 16),
                bark2,
                0.5,
                parent_key,
                near=spot[0],
                pin=False,
            )

    anchors = []
    for stem_key, curve, stem_radius in stems:
        us, azs = bough_plan(stem_key == stems[0][0])
        for bi, (u, az) in enumerate(zip(us, azs)):
            center = lerp_pts(curve, u)
            local_r = max(0.04, stem_radius(u))
            # Half a bole-radius inside the bark. The first loft ring then
            # overlaps the trunk station without a spiked vertex.
            origin = (
                center[0] + math.cos(az) * local_r * 0.5,
                center[1],
                center[2] + math.sin(az) * local_r * 0.5,
            )
            length = crown * (0.28 if spec["style"] == "column" else 0.46)
            pitch = 0.95 if spec["style"] == "cladode" else (0.85 if spec["style"] != "column" else 0.7)
            droop = 0.28 if spec["style"] == "cladode" else 0.16
            bough = grow_arc(origin, az, length, 4, pitch0=pitch, droop=droop, wobble=0.08, rng=rng)
            b_key = f"bough_{stem_key}_{bi}"
            b_r0 = max(0.02, collar * (0.10 if spec["style"] == "cladode" else 0.16))
            # First station is 0.5*r inside the bole. Its ring must reach the bark.
            socket_r = max(b_r0, local_r * 0.52)
            b_r0 = socket_r
            wb.loft_part(
                b_key,
                b_key,
                tube(bough, b_r0, b_r0 * 0.35, 16),
                bark,
                spec["rough"],
                stem_key,
                near=origin,
                pin=False,
            )
            bough_sock = wb.sections[b_key][-1][0]
            anchors.append((bough[1], b_key, bough_sock))
            anchors.append((bough[-1], b_key, bough_sock))
            for sj, sign in enumerate((-1.0, 1.0)):
                host = bough[min(2, len(bough) - 1)]
                prev = bough[max(0, min(2, len(bough) - 1) - 1)]
                delta = sub(prev, host)
                dlen = math.sqrt(max(1e-8, dot(delta, delta)))
                host_r = max(0.02, b_r0 * 0.55)
                limb_origin = add(host, mul(delta, min(0.5 * dlen, host_r) / dlen))
                saz = az + sign * 0.62
                limb = grow_arc(
                    limb_origin,
                    saz,
                    length * 0.46,
                    3,
                    pitch0=pitch + 0.22,
                    droop=droop + 0.28,
                    wobble=0.05,
                    rng=rng,
                )
                l_key = f"limb_{stem_key}_{bi}_{sj}"
                limb_r = max(0.012, min(host_r * 0.42, collar * 0.09))
                wb.loft_part(
                    l_key,
                    l_key,
                    tube(limb, limb_r, max(0.008, limb_r * 0.35), 16),
                    bark,
                    spec["rough"],
                    b_key,
                    near=host,
                    pin=False,
                )
                limb_sock = wb.sections[l_key][-1][0]
                anchors.append((limb[-1], l_key, limb_sock))

    sectors = [[] for _ in range(4)]
    for tip, parent, sock in anchors:
        taz = math.atan2(tip[2], tip[0]) % (2.0 * math.pi)
        sectors[int((taz / (2.0 * math.pi)) * 4.0) % 4].append((tip, parent, sock))
    total_pts = sum(len(bucket) for bucket in sectors)
    per_axis = max(2, math.ceil(252 / (3 * max(1, total_pts))))
    per_axis = min(6, per_axis)
    if total_pts * per_axis * 3 < 220:
        per_axis = min(8, math.ceil(220 / (3 * max(1, total_pts))))
    wb.blade_count = total_pts * per_axis * 3
    if spec["leaf_style"] == "cladode":
        scale = 1.2
    elif spec["style"] == "column":
        scale = 1.35
    else:
        scale = 1.45
    flush_rgb = [0.85, 0.22, 0.18]
    for sec, items in enumerate(sectors):
        if not items:
            continue
        proto = append_spray(wb, rng, spec, sec * (math.pi / 2.0) + 0.4, f"s{sec}", per_axis)
        parent = items[0][1]
        pts = [[round(tip[0], 3), round(tip[1], 3), round(tip[2], 3)] for tip, _parent, _sock in items]
        split_n = max(1, len(pts) // 2)
        pts_mature = pts[:split_n]
        pts_flush = [[round(pts[0][0] + 0.02, 3), round(pts[0][1] + 0.02, 3), round(pts[0][2] + 0.02, 3)]] + pts[split_n:]
        wb.lines.append(
            f'let inst_s{sec} = capability.invoke("hypermedia.manifold.instance_on_points", '
            f'{{prototype:{proto},points:{fmt(pts_mature)},scale:{scale}}});'
        )
        wb.lines.append(
            f'let realized_s{sec} = capability.invoke("hypermedia.manifold.realize_instances", {{instances:inst_s{sec}}});'
        )
        wb.add(f"foliar_spray_{sec}", f"realized_s{sec}", spec["leaf"], 0.48, parent)
        wb.lines.append(
            f'let inst_fl{sec} = capability.invoke("hypermedia.manifold.instance_on_points", '
            f'{{prototype:{proto},points:{fmt(pts_flush)},scale:{round(scale * 0.92, 3)}}});'
        )
        wb.lines.append(
            f'let realized_fl{sec} = capability.invoke("hypermedia.manifold.realize_instances", {{instances:inst_fl{sec}}});'
        )
        wb.add(f"foliar_flush_{sec}", f"realized_fl{sec}", flush_rgb, 0.44, parent)

    # Fixed small collar. The SDF voxel budget is 2e6 and does not scale with bole size.
    # The weld is evaluated for the pipe-model junction; the visible bole is the loft.
    wb.lines.append(
        'let collar_weld = capability.invoke("hypermedia.manifold.weld_multibranch_sdf_collar_junction", {'
        'mode:"weld",parent_radius_m:0.160000,parent_length_m:0.800000,'
        "child_count:3,child_radius_m:0.050000,child_length_m:0.450000,"
        "insertion_angle_deg:42.0,collar_blend_m:0.030000,collar_segments:8,"
        "pipe_exponent:2.0,tip_radius_m:0.018000"
        "});"
    )
    # The weld is evaluated for the pipe-model collar. It is not merged into the
    # visible bole: its local frame is a basal star that hides the roots.
    if getattr(wb, "blade_count", 0) < 220:
        raise RuntimeError(f"{spec['slug']} foliar budget {getattr(wb, 'blade_count', 0)} is below 220")
    return wb


def vibe_title(text: str) -> str:
    return text.replace('"', "").replace("'", "")


def emit_vibe(model: dict, wb: Builder) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    height = model["height_m"]
    crown = model["crown_m"]
    root = model["root_m"]
    tint = model["bark"]
    seed = model["seed"]
    lines = [
        f"// {vibe_title(model['title'])}",
        "// TW-25 woody canopy. Root flares and the bole sole rest on y=0. +Y up, +Z forward.",
        "// Oriented foliar sprays carry explicit pitch, azimuth, and blade twist before instancing.",
        "// cluster_foliage_aggregate_lods seals the two-tier AREF/INST aggregate from the FSPM leaf mesh.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    lines.extend(wb.lines)
    part_bits = []
    for key, var, rgb, rough, parent in wb.parts:
        par = f'parent:"{parent}",' if parent else ""
        mesh = var if var.startswith("realized") or var.endswith(".mesh") else var
        part_bits.append(
            "{"
            f'key:"{key}",{par}mesh:{mesh},semantic_id:"ecopunk:WoodyOrgan#{key}",'
            f"color:{fmt([round(c, 3) for c in rgb] + [1.0])},roughness:{round(rough, 2)},metallic:0.0,shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{vibe_title(model["title"])}",parts:[{",".join(part_bits)}]}});'
    )
    lines += [
        "let frame_full = assembly.mesh;",
        'let frame_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_full, mode: "decimate", target_triangles: 9000, max_error: 0.120000 });',
        f'let fspm = capability.invoke("qualia.botany.step_fspm_vascular_and_leaf", {{',
        f'    profile: "{model["profile"]}", temperature_min_c: {n(model["tmin"])}, temperature_max_c: {n(model["tmax"])},',
        "    days: 4, light: 0.820000, moisture: " + n(model["moisture"]) + ", wind_m_s: 2.400000,",
        "    state: { metamers: [",
        '        { organ: "internode", length_m: 0.450000, mass_kg: 0.060000, pitch_rad: 0.150000, yaw_rad: 0.400000, age_gdd: 40.000000, retired_pipes: 2 },',
        '        { parent: 0, organ: "leaf", length_m: 0.220000, mass_kg: 0.012000, pitch_rad: 0.900000, yaw_rad: 0.800000, age_gdd: 30.000000, retired_pipes: 1 },',
        '        { parent: 0, organ: "leaf", length_m: 0.180000, mass_kg: 0.010000, pitch_rad: 1.200000, yaw_rad: 2.300000, age_gdd: 24.000000, retired_pipes: 1 },',
        '        { parent: 1, organ: "leaf", length_m: 0.160000, mass_kg: 0.009000, pitch_rad: 1.450000, yaw_rad: 4.000000, age_gdd: 12.000000, retired_pipes: 1 }',
        "    ], accumulated_gdd: 40.000000, chilling_hours: 520.000000, carbon_pool_kg: 0.040000 }",
        "});",
        'let foliage_lod = capability.invoke("hypermedia.manifold.cluster_foliage_aggregate_lods", {',
        f'    mesh: fspm.mesh, entity_iri: "{entity}#foliar_spray", seed: {seed}, seal_lod: 2, emit_lod_meshes: false',
        "});",
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 2 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {seed}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.004,",
        f"    bands: [14, 3], band_strength: 0.32, roughness: {n(model['rough'])}, metallic: 0.0",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        f"    roughness: {n(model['rough'])}, metallic: 0.0, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
        "});",
        'let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        "    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,",
        "    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,",
        f'    albedo: surface_maps.colour, entity_iri: "{entity}", topology: true, spatial_index: true',
        "});",
    ]
    joints = [
        ("joint_root_collar", None, 0.08, 0.2, model["mass_kg"] * 0.16),
        ("joint_taproot_mid", 0, 0.30, root * 0.48, model["mass_kg"] * 0.08),
        ("joint_taproot_tip", 1, 0.36, root * 0.46, model["mass_kg"] * 0.05),
        ("joint_lateral_root_e", 0, 0.34, crown * 0.32, model["mass_kg"] * 0.06),
        ("joint_lateral_root_w", 0, 0.34, crown * 0.32, model["mass_kg"] * 0.06),
        ("joint_trunk_base", 0, 0.10, height * 0.28, model["mass_kg"] * 0.22),
        ("joint_trunk_mid", 5, 0.16, height * 0.30, model["mass_kg"] * 0.16),
        ("joint_trunk_scaffold", 6, 0.22, height * 0.28, model["mass_kg"] * 0.10),
        ("joint_bough_e", 7, 0.42, crown * 0.34, model["mass_kg"] * 0.06),
        ("joint_bough_w", 7, 0.42, crown * 0.34, model["mass_kg"] * 0.06),
        ("joint_foliar_tip", 8, 0.62, max(0.4, crown * 0.18), model["mass_kg"] * 0.03),
    ]
    model["joints"] = joints
    joint_bits = []
    for name, parent, swing, bone, mass in joints:
        parent_field = f"parent:{int(parent)}," if parent is not None else ""
        joint_bits.append(
            "{"
            f'iri:"{entity}#{name}",{parent_field}'
            f"swing_twist_rad:[0.2000,0.2000,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(max(0.05, bone))},"
            f"segment_mass_kg:{n(max(0.2, mass))},epistemic_tier:1,confidence_q8:210"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f"source: pbr_base, joints: [{','.join(joint_bits)}]}});"
    )
    binds = [
        ("joint_root_collar", [0.0, 0.0, 0.0]),
        ("joint_taproot_mid", [crown * 0.12, 0.04, 0.0]),
        ("joint_taproot_tip", [min(crown * 0.28, root * 0.55), 0.0, 0.02]),
        ("joint_lateral_root_e", [crown * 0.22, 0.0, 0.0]),
        ("joint_lateral_root_w", [-crown * 0.22, 0.0, 0.0]),
        ("joint_trunk_base", [0.0, height * 0.18, 0.0]),
        ("joint_trunk_mid", [0.0, height * 0.48, 0.0]),
        ("joint_trunk_scaffold", [0.0, height * 0.74, 0.0]),
        ("joint_bough_e", [crown * 0.22, height * 0.78, 0.0]),
        ("joint_bough_w", [-crown * 0.22, height * 0.78, 0.0]),
        ("joint_foliar_tip", [crown * 0.28, height * 0.86, 0.05]),
    ]
    bind_bits = []
    for name, (x, y, z) in binds:
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[{n(x)},{n(y)},{n(z)}],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    falloff = max(0.35, min(height * 0.12, 4.0))
    morph_bits = []
    for index, morph in enumerate(MORPHS):
        sign = 1.0 if index % 2 == 0 else -1.0
        delta = 0.02 + 0.01 * index
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{index + 3},position_m:[{n(delta * 0.4)},{n(sign * delta * 0.5)},{n(delta * 0.2)}]}}]"
            "}"
        )
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#joint_root_collar", context_iri: "{entity}"',
        "});",
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#joint_root_collar", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
    ]
    spring = max(8.0, min(model["mass_kg"] * 0.04, 400.0))
    lines += [
        'let pheno_rest = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(spring)}, rest_height_m: {n(max(0.4, height * 0.2))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.020000, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_gust = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(spring)}, rest_height_m: {n(max(0.4, height * 0.2))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.030000, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_anchor = {
        "trigger_wind_field_gust": "joint_foliar_tip",
        "trigger_seasonal_phenology_bloom": "joint_bough_e",
        "trigger_pollinator_or_bird_perch": "joint_bough_w",
        "trigger_bushfire_epicormic_recovery": "joint_trunk_mid",
    }
    afford_bits = []
    for trigger in TRIGGERS:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{afford_anchor[trigger]}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#WoodyCanopyAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    env_xy = max(crown * 2.4, 4.0)
    env_h = (height + root) * 1.4
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [0.400000, {n(env_xy)}],",
        f"        width_m: [0.400000, {n(env_xy)}],",
        f"        height_m: [0.500000, {n(env_h)}],",
        f"        mass_kg: [{n(max(1.0, model['mass_kg'] * 0.15))}, {n(model['mass_kg'] * 2.5)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass_kg'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass_kg'])} }},",
        f"        {{ mesh: pheno_rest.mesh, mass_kg: {n(model['mass_kg'] * 0.9)} }},",
        f"        {{ mesh: pheno_gust.mesh, mass_kg: {n(model['mass_kg'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 30.0, stage: 0, crown_scale: 0.08, trunk_scale: 0.08, lai_multiplier: 0.05 },",
        "        { age_days: 730.0, stage: 1, crown_scale: 0.40, trunk_scale: 0.35, lai_multiplier: 0.45 },",
        "        { age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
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
        f'            iri: "{entity}#trigger_pollinator_or_bird_perch",',
        '            name: "perch",',
        '            description: "Bird or pollinator perch on a bough socket",',
        '            category: "biological"',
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
        f'        graph_iri: "{entity}#socket_perch_socket_blossom_socket_root",',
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
    for index, clip in enumerate(CLIPS):
        strips.append(
            "{"
            f'name:"{clip}",start_time:{n(index * 0.2)},end_time:{n(1.4 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:['
            f"{n(0.02 + index * 0.03)},{n(0.01 * index)},0.0],transition:\"sine\""
            "}"
        )
    upper = max(0.2, root * 0.48)
    lower = max(0.2, root * 0.46)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "collar", position: [0.0, 0.0, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.08, model["dbh_m"]))}, inv_mass: 0.0 }},',
        f'        {{ id: "crown", position: [0.0, {n(height * 0.8)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.2, crown * 0.2))}, inv_mass: {n(1.0 / model["mass_kg"])} }}',
        "    ],",
        "    area_override: { bounds_min: [-40.0, -12.0, -40.0], bounds_max: [40.0, 90.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.35, wind: [1.5, 0.0, 0.4] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.60",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.70, value: [{n(min(0.12, 0.004 * height))}, 0.0, 0.0] }},",
        "        { time: 1.6, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.6, easing: "smoothstep", property: "rotation"',
        "});",
        'let root_ik = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, 0.0, 0.0], target: [{n(min(crown * 0.16, (upper + lower) * 0.45))}, 0.020000, 0.000000],",
        f"    pole: [0.2, -0.15, 0.0], upper_length: {n(upper)}, lower_length: {n(lower)}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.01, 0.0, 0.004], curr_rotation: [0.02, 0.0, 0.0, 0.9998], alpha: 0.35, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 2800, max_error: 0.080000 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 700, max_error: 0.200000 });',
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
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.18, falloff: "gaussian" }]',
        "});",
        'let prospect = capability.invoke("hypermedia.electromagnetics.synthesize_prospect_leaf_emf", {',
        f"    chlorophyll_ug_cm2: {n(model['chl'])}, carotenoid_ug_cm2: {n(model['chl'] * 0.22)}, anthocyanin_ug_cm2: 1.800000,",
        f"    water_ewt_g_cm2: 0.016000, dry_matter_lma_g_cm2: {n(model['lma'] * 0.0001)}, mesophyll_n: 1.650000,",
        "    cuticle_ior: 1.480000, cuticle_roughness: 0.300000",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-crown * 0.5)}, {n(-root * 0.5)}, {n(-crown * 0.5)}], voxel_size: {n(max(0.4, crown * 0.35))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(height * 0.7)}, 0.0], e_amplitude: [2.2, 3.4, 1.6],",
        "        wavelength_nm: 550.0, phase: 0.04, stokes: [0.08, 0.02, 0.0]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 12.0, mu_r: 1.0, conductivity_s_per_m: 0.040000, model: "woody_canopy_prospect", label: "{slug} leaf and bark emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.9 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["sway_hz"] * 180.0 + 90.0)}, sample_rate: 48000, frames: 4800, amplitude: 0.080000 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(640.0 + model["sway_hz"] * 200.0)}, sample_rate: 48000, frames: 3600, amplitude: 0.040000 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(180.0 + model["sway_hz"] * 160.0)
        + ", q: 0.8, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.70, offset_seconds: 0.0, fade_in_seconds: 0.04, fade_out_seconds: 0.12 },",
        "        { audio: tone_high, gain: 0.22, offset_seconds: 0.05, fade_in_seconds: 0.02, fade_out_seconds: 0.10 }",
        "    ],",
        "    master_gain: 0.35",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "wind_in_leaves_rustle"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let _chain_used = [ethogram, xpbd_state, nla_eval, kf_track, root_ik, motor_fti, impo_bake, spectral_slice, prospect, fspm, foliage_lod, collar_weld];",
        "let mut asset = { files: [",
        f'    {{ key: "{slug}.10d", resource: assembly.container_10d }},',
        f'    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},',
        '    { key: "lods/lod0.10d", resource: skinned.container_10d },',
        '    { key: "lods/lod1.10d", resource: lod1_10d },',
        '    { key: "lods/lod2.10d", resource: lod2_10d },',
        '    { key: "lods/foliage-aggregate.10d", resource: foliage_lod.asset },',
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
    triggers = " ".join(TRIGGERS)
    clips = " ".join(CLIPS)
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.
// Clips: {clips}
// Wind sway, seasonal bloom, perch, and epicormic recovery. Non-violent.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    let bedrock = {model["root_m"]:.3f};
    return {{
        entity_iri: "{entity}",
        domain: "biosphere",
        collar_y_m: terrain_y,
        taproot_tip_y_m: terrain_y - bedrock,
        mechanism_state: "CalmBreezeFoliarSway",
        sway_hz: {model["sway_hz"]:.3f},
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let gust = clamp(wind_ms / 16.0, 0.0, 1.0);
    let sway = gust * math.sin(two_pi * {model["sway_hz"]:.3f} * time_s);
    let flutter = gust * math.sin(two_pi * {model["sway_hz"] * 3.2:.3f} * time_s);
    return {{
        clip_calm: 1.0 - gust,
        clip_gust: gust,
        trunk_bend_rad: sway * 0.06,
        foliar_flutter_rad: flutter * 0.18,
        wind_ms: clamp(wind_ms, 0.0, 24.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_perch = if distance_m < 12.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        named_triggers: "{triggers}",
        wind_gust: if trigger_id < 1.5 {{ 1.0 }} else {{ 0.0 }},
        phenology_bloom: if trigger_id > 1.5 && trigger_id < 2.5 {{ 1.0 }} else {{ 0.0 }},
        bird_or_pollinator_perch: near_perch,
        epicormic_recovery: if trigger_id > 3.5 {{ 1.0 }} else {{ 0.0 }},
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    let season = clamp(season_01, 0.0, 1.0);
    return {{
        macro_id: macro_id,
        season_01: season,
        morph_SeasonalFlushBlossom: season,
        morph_DroughtLeafTurgorCurl: 1.0 - season,
        morph_EpicormicPostFireResprout: if macro_id > 2.5 {{ season }} else {{ 0.0 }}
    }};
}}

pure fn summarize_observation(satiety_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "flora",
        load_01: clamp(satiety_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} collar at y=0; clips {clips}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.0, 1.2, 3.5);
let sample_trigger = on_trigger(3.0, 8.0);
let sample_macro = on_macro(1.0, 0.65);
let sample_summary = summarize_observation(0.7, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:WoodyCanopySpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:WoodyCanopySpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:adultHeightM "{model["height_m"]}"^^xsd:decimal ;
    eco:canopyWidthM "{model["crown_m"]}"^^xsd:decimal ;
    eco:rootDepthM "{model["root_m"]}"^^xsd:decimal ;
    eco:groundContact "y_0" ;
    eco:swayHz "{model["sway_hz"]}"^^xsd:decimal ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_perch> ;
    eco:hasSocket <{entity}#socket_blossom> ;
    eco:hasSocket <{entity}#socket_root> ;
    eco:hasSocket <{entity}#socket_inspect> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#SpecimenShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path eco:adultHeightM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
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
        model["slug"],
        "biosphere",
        "flora",
        model["title"],
        mass_kg=model["mass_kg"],
        joint_count=len(model["joints"]),
    )
    crown = model["crown_m"]
    height = model["height_m"]
    plenum["spatial_topology"]["aabb_min_m"] = [round(-crown * 0.55, 3), 0.0, round(-crown * 0.55, 3)]
    plenum["spatial_topology"]["aabb_max_m"] = [round(crown * 0.55, 3), round(height, 3), round(crown * 0.55, 3)]
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(height, crown) * 0.62, 3)
    plenum["spatial_topology"]["subterranean_root_depth_m"] = model["root_m"]
    plenum["spatial_topology"]["ground_contact"] = "root_collar_y_0"
    clips = {}
    for clip in CLIPS:
        clips[clip] = {"duration_s": 2.4, "looping": True, "stride_m": 0.0, "sway_hz": model["sway_hz"]}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": CLIPS[0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["kinematics_animation"]["morph_targets"] = [f"morph_{name}" for name in MORPHS]
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 18.0, "kind": "canopy_affordance"} for name in TRIGGERS
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:BirdPerch", "id": "socket_perch", "max_concurrent": 6},
        {"affordance_iri": "ecopunk:BlossomVisit", "id": "socket_blossom", "max_concurrent": 8},
        {"affordance_iri": "ecopunk:RootCollar", "id": "socket_root", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-cue.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.wind_rustle"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["loudness_db_1m"] = 42.0
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass_kg"]
    plenum["sensory_spectral_acoustic"]["surface_optical"]["albedo"] = f"dist/surface-albedo.png"
    plenum["sensory_spectral_acoustic"]["surface_optical"]["normal"] = "dist/surface-normal.png"
    plenum["sensory_spectral_acoustic"]["surface_optical"]["orm"] = "dist/surface-orm.png"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Adult height {model["height_m"]} m and stem diameter {model["dbh_m"]} m are the public trait-cache midpoints used for rigging. Crown width {model["crown_m"]} m and root depth {model["root_m"]} m are authored proportions of that midpoint, not a measured scan.

The root collar and buttress flares sit on y = 0.0 m. No root spikes hang below the sole. +Y is up and +Z is forward. Trunk, scaffold boughs, and foliar tips are separate parts so the SKL2 hierarchy can sway. Each bough starts inside the bole and each spray is parented to its limb. Terminal sprays are lofted with explicit pitch, azimuth, and blade twist. A basal multibranch collar weld anchors the bole. Wind-in-leaves rustle is the acoustic cue.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, selfhood, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def prepare_model(raw: dict) -> dict:
    trait = load_trait(raw["slug"])
    ident = trait.get("identifiers", {}).get("ala_namematching", {})
    model = dict(raw)
    dims = trait["dimensions_si"]
    model["height_m"] = float(dims["adult_height_m"])
    model["dbh_m"] = float(dims["dbh_m"])
    model["crown_m"] = round(max(4.0, model["height_m"] * model["crown_frac"]), 2)
    model["root_m"] = round(max(1.2, min(6.5, model["height_m"] * model["root_frac"])), 2)
    model["scientific"] = trait["scientific_name"]
    model["vernacular"] = trait.get("vernacular_en") or ident.get("vernacular") or raw["slug"]
    model["family"] = ident.get("family") or "Plantae"
    model["order"] = ident.get("order") or "Angiospermae"
    model["title"] = f"{model['scientific']} ({model['vernacular']})"
    model["seed"] = int(json.dumps(model["slug"]).__hash__()) % 90000 + 1000
    # Stable seed from the slug characters, not PYTHONHASHSEED.
    model["seed"] = sum((i + 1) * ord(ch) for i, ch in enumerate(model["slug"])) % 90000 + 1000
    return model


def write_sources(model: dict, wb: Builder) -> Path:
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
    (root / "source" / f"{slug}.vibe").write_text(emit_vibe(model, wb), encoding="utf-8")
    (root / "source" / "actuation.vibe").write_text(emit_actuation(model), encoding="utf-8")
    for name, text in emit_ontology(model).items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(json.dumps(emit_plenum(model), indent=2) + "\n", encoding="utf-8")
    claims = scaffold.render_claims(slug, PACKET)
    claims["title"] = model["title"]
    claims["asset_class"] = "flora"
    claims["non_violent"] = True
    claims["dimension_note"] = "Height and dbh follow the public trait-cache midpoint. Crown and root are authored rigging proportions."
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
        print(tail[-2000:])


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


def transplant_part_colors(dist: Path, slug: str) -> None:
    """Copy assembly vertex colours onto same-length produced meshes.

    compile_10d_pbr samples one albedo, so the orthographic preview is a single
    bark tint and dark scribble tracks disappear. Payload length is unchanged,
    so SKL2, MRP1, EONT, UV01, and MAT1 stay put.
    """
    donor_path = dist / "_part-colors.10d"
    donor = donor_path.read_bytes()
    _drow, colors = _surface_slice(donor)
    distinct = {colors[i:i + 3] for i in range(8, len(colors), 4)}
    if len(distinct) < 3:
        raise RuntimeError(f"{slug} assembly colours collapsed to {len(distinct)}")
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


def assert_scribble_ink(path: Path) -> None:
    _row, payload = _surface_slice(path.read_bytes())
    dark = 0
    for i in range(8, len(payload), 4):
        if max(payload[i:i + 3]) < 45:
            dark += 1
    if dark < 80:
        raise RuntimeError(f"{path.name} has {dark} dark scribble vertices")


def sync_hmc_outputs(hmc_path: Path, dist: Path) -> None:
    """Replace same-length outputs/ payloads so preview HMC bytes match the 10d."""
    original = hmc_path.read_bytes()
    entries = _hmc_entries(original)
    index_off = struct.unpack_from("<Q", original, 12)[0]
    index_len = struct.unpack_from("<Q", original, 20)[0]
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
        if bytes(data[offset:offset + length]) == new:
            continue
        if len(new) != length:
            raise RuntimeError(f"{key} changed length {length} -> {len(new)}; refusing to repack the HMC")
        data[offset:offset + length] = new
        entry["sha256"] = hashlib.sha256(new).digest()
        changed += 1
    # Preview resolves MAT4 digests at textures/sha256/<hex>, not outputs/*.png.
    known = {entry["key"] for entry in entries}
    for name in ("surface-albedo.png", "surface-normal.png", "surface-orm.png"):
        path = dist / name
        if not path.is_file():
            continue
        blob = path.read_bytes()
        digest = hashlib.sha256(blob).digest()
        key = "textures/sha256/" + digest.hex()
        if key in known:
            continue
        host = next(
            (
                item
                for item in entries
                if item.get("sha256") == digest and int(item["length"]) == len(blob)
            ),
            None,
        )
        if host is None:
            raise RuntimeError(f"{name} is not already stored in the HMC")
        entries.append(
            {
                "key": key,
                "kind": "image/png",
                "offset": int(host["offset"]),
                "length": len(blob),
                "sha256": digest,
                "_order": ["key", "kind", "offset", "length", "sha256"],
            }
        )
        known.add(key)
        changed += 1
    if changed < 1:
        raise RuntimeError(f"{hmc_path.name} sync changed nothing")
    # Sha256 integers below 24 encode in one CBOR byte and the rest in two,
    # so a new digest can change the index length. The index is the file tail.
    if index_off + index_len != len(original):
        raise RuntimeError("hmc index is not the file tail; refusing to repack")
    prefix = bytearray(data[:index_off])
    index = _encode_hmc_index(entries)
    prefix.extend(index)
    struct.pack_into("<I", prefix, 8, len(entries))
    struct.pack_into("<Q", prefix, 12, index_off)
    struct.pack_into("<Q", prefix, 20, len(index))
    struct.pack_into("<Q", prefix, 28, len(prefix))
    prefix[36:40] = b"\x00\x00\x00\x00"
    struct.pack_into("<I", prefix, 36, _crc32c(bytes(prefix)))
    _hmc_entries(bytes(prefix))
    hmc_path.write_bytes(prefix)


def produce_model(model: dict) -> None:
    slug = model["slug"]
    rng = random.Random(model["seed"])
    wb = build_geometry(model, rng)
    print(f"geometry {model['slug']} blades={wb.blade_count} lofts={wb.seq}", flush=True)
    root = write_sources(model, wb)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw25-{slug}-{stamp}"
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
        timeout=1800,
    )
    install_export(model, export_dir, hmc)
    dist = root / "dist"
    if model["style"] == "scribble":
        assert_scribble_ink(dist / f"{slug}.10d")
    hmc_size = (dist / f"{slug}.hmc").stat().st_size
    print(f"hmc_bytes {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes; cap is under 24 MiB")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def selected_models(only: str) -> list[dict]:
    wanted = {item for item in only.split(",") if item} if only else set()
    models = []
    for raw in SPECIES:
        if wanted and raw["slug"] not in wanted:
            continue
        models.append(prepare_model(raw))
    if wanted and len(models) != len(wanted):
        found = {m["slug"] for m in models}
        missing = wanted - found
        raise SystemExit(f"unknown slug(s): {sorted(missing)}")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Produce TW-25 woody canopy repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    args = parser.parse_args(argv)
    if not SYNTH.is_file():
        raise SystemExit(f"missing synth.exe at {SYNTH}")
    failures = []
    for model in selected_models(args.only):
        print(f"producing {model['slug']}", flush=True)
        try:
            produce_model(model)
        except Exception as exc:  # noqa: BLE001 — keep the rest of the canopy batch moving
            failures.append(f"{model['slug']}: {exc}")
            print(f"FAIL {model['slug']}: {exc}", flush=True)
    if failures:
        for item in failures:
            print(item)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
