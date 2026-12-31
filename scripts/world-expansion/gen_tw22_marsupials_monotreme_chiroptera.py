#!/usr/bin/env python3
"""TW-22 / TR-07: eleven sculpted Australian mammal repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. The generator
stays in this folder. Produce and preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit or push.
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
PACKET = "TW-22"
TRAITS = HERE / "trait-cache"
FOOT_TOKENS = ("paw", "claw")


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
    kind = part[2]
    geom = part[3]
    if kind == "bundle":
        flat = []
        for secs in geom:
            flat.extend(secs)
        return flat
    if kind == "instances":
        sections, points = geom
        flat = []
        for point in points:
            for ring in sections:
                flat.append([[p[0] + point[0], p[1] + point[1], p[2] + point[2]] for p in ring])
        return flat
    if kind == "organic":
        return geom
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        rings = []
        for i in range(3):
            y = y0 + (y1 - y0) * (i / 2.0)
            rings.append([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]])
        return rings
    return _tube_rings(geom)


def part_bounds(part):
    kind = part[2]
    geom = part[3]
    if kind in ("organic", "bundle", "instances"):
        rings = sections_for(part)
        xs = [p[0] for ring in rings for p in ring]
        ys = [p[1] for ring in rings for p in ring]
        zs = [p[2] for ring in rings for p in ring]
        return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))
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
    if kind in ("organic", "bundle", "instances"):
        pts = [p for ring in sections_for(part) for p in ring]
        count = float(len(pts))
        return (
            sum(p[0] for p in pts) / count,
            sum(p[1] for p in pts) / count,
            sum(p[2] for p in pts) / count,
        )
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


def shift_part(part, dy):
    key, parent, kind, geom, rgb, rough, metal, semantic = part
    if kind == "organic":
        geom = [[[p[0], round(p[1] + dy, 5), p[2]] for p in ring] for ring in geom]
    elif kind == "bundle":
        geom = [
            [[[p[0], round(p[1] + dy, 5), p[2]] for p in ring] for ring in secs]
            for secs in geom
        ]
    elif kind == "instances":
        sections, points = geom
        geom = (sections, [(p[0], round(p[1] + dy, 5), p[2]) for p in points])
    elif kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        geom = (x0, x1, y0 + dy, y1 + dy, z0, z1)
    else:
        x0, y0, z0, x1, y1, z1, hu, hs = geom
        geom = (x0, y0 + dy, z0, x1, y1 + dy, z1, hu, hs)
    return (key, parent, kind, geom, rgb, rough, metal, semantic)


def lift_to_ground(parts: list) -> list:
    low = min(part_bounds(part)[2] for part in parts)
    if abs(low) < 1e-8:
        return parts
    return [shift_part(part, -low) for part in parts]


def enforce_plantar(parts: list) -> tuple[list, list[str]]:
    plantar = [i for i, part in enumerate(parts) if any(tok in part[0] for tok in FOOT_TOKENS)]
    if not plantar:
        raise RuntimeError("no paw or claw parts")
    floor = min(part_bounds(parts[i])[2] for i in plantar)
    limit = floor + 0.0035
    raised = []
    out = []
    plantar_set = set(plantar)
    for i, part in enumerate(parts):
        if i in plantar_set or part_bounds(part)[2] >= limit - 1e-9:
            out.append(part)
            continue
        dy = limit - part_bounds(part)[2]
        out.append(shift_part(part, dy))
        raised.append(part[0])
    return out, raised


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def y_floor_for(radius: float) -> float:
    return float(radius) * 1.86 + 0.0045


def station(x, y, z, rx, ry):
    return ((float(x), float(y), float(z)), max(0.0004, float(rx)), max(0.0004, float(ry)))


def add_organic(parts, key, parent, spine, rgb, semantic, rough=0.56, metal=0.02, k=22, kind="ellipse", **ring_kw):
    sections = loft_sections(spine, k=k, kind=kind, frame="lateral", collar_frac=0.20, **ring_kw)
    parts.append((key, parent, "organic", sections, tuple(rgb), float(rough), float(metal), semantic))


def add_bundle(parts, key, parent, spines, rgb, semantic, rough=0.4, metal=0.04):
    """Many closed lofts welded later into one joint, so the rig stays within 128 joints."""
    if len(spines) < 1:
        raise RuntimeError(f"{key} bundle is empty")
    parts.append((key, parent, "bundle", spines, tuple(rgb), float(rough), float(metal), semantic))


def add_quad_limb(parts, ctx, sign, side, kind):
    """Overlapping cubic limb: scapula/hip through a flat plantar paw on y=0."""
    L = ctx["L"]
    tr = ctx["torso_r"]
    ty = ctx["torso_y"]
    colors = ctx["colors"]
    if ctx.get("stout"):
        hind = kind != "fore"
        z0 = ctx["z_hip"] if hind else ctx["z_shoulder"]
        parent0 = "pelvis" if hind else "abdomen_ribcage"
        if hind:
            names = [f"hip_{side}", f"femur_{side}", f"tibia_{side}", f"tarsus_{side}", f"pes_paw_{side}"]
        else:
            names = [f"scapula_{side}", f"humerus_{side}", f"radius_{side}", f"carpus_{side}", f"manus_paw_{side}"]
        paw_len = max(0.018, 0.07 * L)
        paw_ry = max(0.008, 0.035 * L)
        r_in = max(0.014, tr * 0.62)
        x_in = sign * tr * 0.18
        y_in = ty + tr * 0.35
        z_paw = z0 + (0.015 * L if hind else 0.04 * L)
        x_paw = sign * tr * 1.05
        chain = [
            (x_in, y_in, z0),
            (sign * tr * 0.62, max(0.03, y_in * 0.62), z0 * 0.65 + z_paw * 0.35),
            (sign * tr * 0.9, max(0.018, y_in * 0.28), z_paw),
            (x_paw, 0.014, z_paw + paw_len * 0.15),
            (x_paw, 0.008, z_paw + paw_len * 0.55),
        ]
        rads = [r_in, r_in * 0.78, r_in * 0.56, r_in * 0.4, r_in * 0.3]
        prev = parent0
        limb_color = colors.get("limb", colors["body"])
        for index, name in enumerate(names[:4]):
            a, b = chain[index], chain[index + 1]
            mid = tuple((a[axis] + b[axis]) * 0.5 for axis in range(3))
            ra, rb = rads[index], rads[index + 1]
            add_organic(
                parts, name, prev,
                [
                    station(*a, ra, ra * 0.82),
                    station(*mid, (ra + rb) * 0.48, (ra + rb) * 0.4),
                    station(*b, rb, rb * 0.82),
                ],
                limb_color, "limb", rough=0.66, metal=0.02, k=20,
            )
            prev = name
        toe = chain[4]
        add_organic(
            parts, names[4], prev,
            [
                station(*chain[3], rads[3], paw_ry * 0.55),
                station(toe[0], 0.007, toe[2], rads[4] * 0.8, paw_ry),
                station(toe[0], 0.004, toe[2] + paw_len * 0.35, rads[4] * 0.35, paw_ry * 0.62),
            ],
            limb_color, "paw", rough=0.7, metal=0.02, k=20,
        )
        return {"x": toe[0], "z": toe[2] + paw_len * 0.2, "y": 0.004, "rx": rads[4], "ry": paw_ry, "len": paw_len, "side": side, "sign": sign}
    limb_r = ctx["limb_r"]
    hind = kind != "fore"
    scale = ctx["hind_scale"] if hind else 1.0
    z0 = ctx["z_hip"] if hind else ctx["z_shoulder"]
    x0 = sign * tr * (0.55 if hind else 0.72)
    y0 = ty * (0.78 if hind else 0.92)
    x1 = sign * tr * (1.05 if hind else 1.15)
    y1 = ty * (0.58 if hind else 0.64)
    z1 = z0 + (-0.03 * L if hind else 0.04 * L)
    x2 = sign * tr * (0.92 if hind else 1.02)
    y2 = max(0.028 * L, ty * 0.30)
    z2 = z0 + (-0.01 * L if hind else 0.07 * L)
    x3 = sign * tr * (0.78 if hind else 0.90)
    y3 = max(0.028 * L, ty * 0.28)
    z3 = z0 + (0.035 * L if hind else 0.095 * L)
    paw_len = max(0.014, (0.11 if hind else 0.075) * L * min(scale, 2.05))
    z_toe = z3 + paw_len * (0.85 if hind else 1.0)
    r0 = limb_r * (1.35 if hind else 1.15)
    r1 = limb_r * (1.05 if hind else 0.92)
    r2 = limb_r * 0.72
    r3 = limb_r * 0.55
    if hind:
        names = [f"hip_{side}", f"femur_{side}", f"tibia_{side}", f"tarsus_{side}", f"pes_paw_{side}"]
        parent0 = "pelvis"
    else:
        names = [f"scapula_{side}", f"humerus_{side}", f"radius_{side}", f"carpus_{side}", f"manus_paw_{side}"]
        parent0 = "abdomen_ribcage"
    spans = [
        [
            station(x0, y0, z0, r0, r0 * 0.86),
            station((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5, r0 * 0.82, r0 * 0.74),
            station(x1, y1, z1, r1, r1 * 0.9),
        ],
        [
            station(x1, y1, z1, r1 * 0.95, r1 * 0.88),
            station((x1 + x2) * 0.5, (y1 + y2) * 0.55, (z1 + z2) * 0.5, r1 * 0.78, r1 * 0.72),
            station(x2, y2, z2, r2, r2 * 0.92),
        ],
        [
            station(x2, y2, z2, r2, r2 * 0.9),
            station((x2 + x3) * 0.5, (y2 + y3) * 0.5, (z2 + z3) * 0.5, r2 * 0.82, r2 * 0.78),
            station(x3, y3, z3, r3, r3 * 0.9),
        ],
        [
            station(x3, y3, z3, r3 * 0.95, r3 * 0.86),
            station(x3, y3 * 0.72, z3 + paw_len * 0.18, r3 * 0.72, r3 * 0.66),
            station(x3, max(0.02 * L, y3 * 0.55), z3 + paw_len * 0.32, r3 * 0.5, r3 * 0.46),
        ],
    ]
    prev = parent0
    for name, spine in zip(names[:4], spans):
        add_organic(parts, name, prev, spine, colors["limb"], "limb", rough=0.62, metal=0.02, k=22)
        prev = name
    paw_rx = max(0.0016, 0.012 * L)
    paw_ry = max(0.004, 0.026 * L) * (min(scale, 1.8) if hind else 1.0)
    contact_rx = max(0.0008, paw_rx * 0.42)
    y_contact = contact_rx * 1.28
    paw = [
        station(x3, y3 * 0.92, z3, max(contact_rx, r3 * 0.75), paw_ry * 0.48),
        station(x3, max(y3 * 0.42, y_contact * 2.4), z3 + paw_len * 0.42, paw_rx * 0.72, paw_ry),
        station(x3, y_contact, z_toe, contact_rx, paw_ry * 0.46),
    ]
    add_organic(parts, names[4], prev, paw, colors["limb"], "paw", rough=0.7, metal=0.03, k=22)
    return {"x": x3, "z": z_toe, "y": y_contact, "rx": paw_rx, "ry": paw_ry, "len": paw_len, "side": side, "sign": sign}


def _bone(a, b, r0, r1):
    mid = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5)
    return [
        station(*a, r0, r0 * 0.82),
        station(*mid, (r0 + r1) * 0.46, (r0 + r1) * 0.4),
        station(*b, r1, r1 * 0.78),
    ]


def add_fox_wing(parts, ctx, sign, side):
    """Scalloped dactylopatagium on five elongated digits. Not a rectangular slab."""
    colors = ctx["colors"]
    L = ctx["L"]
    half = max(0.22, ctx["span"] * 0.46)
    tr = ctx["torso_r"]
    y_sh = ctx["torso_y"] + tr * 0.15
    r_bone = max(0.0035, ctx["limb_r"] * 0.9)
    z_sh = ctx["z_shoulder"]
    y_lead = y_sh + 0.012 * L
    y_trail = y_sh - 0.02 * L
    x_body = sign * tr * 0.85
    x_el = sign * half * 0.38
    x_wr = sign * half * 0.62
    x_tip = sign * half * 0.98
    p_root = (sign * tr * 0.35, y_sh, z_sh)
    p_sh = (x_body, y_sh, z_sh)
    p_el = (x_el, y_lead - 0.01 * L, z_sh - 0.02 * L)
    p_wr = (x_wr, y_lead - 0.015 * L, z_sh + 0.015 * L)
    add_organic(parts, f"scapula_{side}", "abdomen_ribcage", _bone(p_root, p_sh, r_bone, r_bone * 0.9), colors["limb"], "limb", k=16)
    add_organic(parts, f"humerus_{side}", f"scapula_{side}", _bone(p_sh, p_el, r_bone * 0.9, r_bone * 0.7), colors["limb"], "limb", k=16)
    add_organic(parts, f"radius_{side}", f"humerus_{side}", _bone(p_el, p_wr, r_bone * 0.7, r_bone * 0.5), colors["limb"], "limb", k=16)
    p_car = (x_wr + sign * 0.02 * L, p_wr[1], p_wr[2] + 0.012 * L)
    add_organic(parts, f"carpus_{side}", f"radius_{side}", _bone(p_wr, p_car, r_bone * 0.48, r_bone * 0.36), colors["limb"], "limb", k=16)
    digits = [
        ("digit2", (sign * half * 0.78, y_lead + 0.01 * L, z_sh + 0.10 * L), 0.34),
        ("digit3", (x_tip, y_lead + 0.02 * L, z_sh + 0.03 * L), 0.30),
        ("digit4", (sign * half * 0.88, (y_lead + y_trail) * 0.55, z_sh - 0.05 * L), 0.28),
        ("digit5", (sign * half * 0.70, y_trail, z_sh - 0.12 * L), 0.26),
    ]
    for name, tip, scale in digits:
        add_organic(
            parts, f"{name}_{side}", f"carpus_{side}",
            _bone(p_wr, tip, r_bone * 0.32 * scale / 0.3, r_bone * 0.12),
            colors["membrane"], "digit", rough=0.48, k=16,
        )
    thumb = (x_wr + sign * 0.01 * L, p_wr[1] + 0.025 * L, p_wr[2] + 0.035 * L)
    add_organic(parts, f"pollex_{side}", f"carpus_{side}", _bone(p_wr, thumb, r_bone * 0.28, r_bone * 0.12), colors["limb"], "pollex", k=16)
    chord = max(0.04, 0.16 * L)
    thick = max(0.0016, 0.006 * L)
    # Almost pure lateral tangent so the scallop stays a thin chord, not a vertical wall.
    prox = [
        station(sign * tr * 0.9, y_sh, z_sh, thick, chord * 0.35),
        station(sign * half * 0.28, y_sh - 0.004 * L, z_sh - 0.01 * L, thick * 0.8, chord * 0.72),
        station(sign * half * 0.46, y_sh - 0.008 * L, z_sh - 0.012 * L, thick * 0.65, chord * 0.88),
        station(x_wr, y_sh - 0.006 * L, z_sh, thick * 0.5, chord * 0.4),
    ]
    add_organic(
        parts, f"wing_membrane_prox_{side}", f"humerus_{side}", prox, colors["membrane"], "patagium",
        rough=0.74, k=20, kind="scallop", lobes=6, amplitude=0.14,
    )
    dist = [
        station(x_wr, y_sh - 0.004 * L, z_sh, thick * 0.55, chord * 0.42),
        station(sign * half * 0.76, y_sh - 0.01 * L, z_sh - 0.008 * L, thick * 0.4, chord * 0.95),
        station(sign * half * 0.9, y_sh - 0.012 * L, z_sh - 0.01 * L, thick * 0.32, chord * 0.62),
        station(x_tip, y_sh - 0.006 * L, z_sh, thick * 0.26, chord * 0.2),
    ]
    add_organic(
        parts, f"wing_membrane_dist_{side}", f"digit3_{side}", dist, colors["membrane"], "patagium",
        rough=0.76, k=20, kind="scallop", lobes=7, amplitude=0.16,
    )


def build_parts(spec, length, tail_m, span_m):
    plan = spec["plan"]
    colors = spec["colors"]
    L = float(length)
    frac = {
        "echidna": 0.16,
        "possum": 0.13,
        "glider": 0.12,
        "quoll": 0.115,
        "antechinus": 0.14,
        "bandicoot": 0.125,
        "rakali": 0.13,
        "flying_fox": 0.16,
    }[plan]
    tr = max(0.007, frac * L)
    clearance = max(0.016, 0.07 * L)
    if plan == "echidna":
        clearance = max(0.012, 0.05 * L)
    ty = tr * 1.45 + clearance
    if plan == "echidna":
        ty = 0.058
    limb_r = max(0.0022, tr * (0.32 if plan != "flying_fox" else 0.26))
    rear = -0.38 * L
    front = 0.30 * L
    if plan == "flying_fox":
        rear = -0.22 * L
        front = 0.18 * L
    if plan == "echidna":
        rear = -0.42 * L
        front = 0.20 * L
    ctx = {
        "L": L,
        "torso_r": tr,
        "torso_y": ty,
        "paw_h": max(0.004, 0.02 * L),
        "limb_r": limb_r,
        "colors": colors,
        "z_hip": rear * 0.52,
        "z_shoulder": front * 0.38,
        "hind_scale": float(spec.get("hind_scale", 1.0)),
        "span": float(span_m),
        "stout": plan == "echidna",
    }
    parts = []
    if plan == "echidna":
        # Low oval monotreme. Bottom of the dome sits just above the ground, not on stilts.
        pelvis = [
            station(0, 0.048, rear, 0.026, tr * 0.92),
            station(0, 0.056, rear * 0.55, 0.036, tr * 1.08),
            station(0, 0.060, rear * 0.12, 0.040, tr * 1.16),
        ]
        abdomen = [
            station(0, 0.062, 0.0, 0.044, tr * 1.28),
            station(0, 0.058, front * 0.35, 0.038, tr * 1.12),
            station(0, 0.050, front * 0.72, 0.030, tr * 0.9),
            station(0, 0.044, front, 0.022, tr * 0.62),
        ]
    elif plan == "flying_fox":
        pelvis = [
            station(0, ty, rear, tr * 0.72, tr * 0.64),
            station(0, ty * 1.05, rear * 0.35, tr * 0.88, tr * 0.78),
            station(0, ty * 1.02, 0.0, tr * 0.82, tr * 0.74),
        ]
        abdomen = [
            station(0, ty * 1.02, 0.02 * L, tr * 0.9, tr * 0.8),
            station(0, ty * 1.1, front * 0.4, tr * 0.98, tr * 0.86),
            station(0, ty * 1.02, front * 0.8, tr * 0.68, tr * 0.6),
            station(0, ty * 0.98, front * 1.1, tr * 0.48, tr * 0.44),
        ]
    elif plan == "glider":
        pelvis = [
            station(0, ty * 0.94, rear, tr * 0.62, tr * 0.7),
            station(0, ty * 1.1, rear * 0.4, tr * 0.8, tr * 0.86),
            station(0, ty * 1.16, rear * 0.05, tr * 0.72, tr * 0.78),
        ]
        abdomen = [
            station(0, ty * 1.14, 0.02 * L, tr * 0.74, tr * 0.82),
            station(0, ty * 1.22, front * 0.35, tr * 0.82, tr * 0.9),
            station(0, ty * 1.1, front * 0.72, tr * 0.6, tr * 0.68),
            station(0, ty * 1.0, front, tr * 0.44, tr * 0.5),
        ]
    else:
        pelvis = [
            station(0, ty * 0.96, rear, tr * 0.74, tr * 0.68),
            station(0, ty * 1.04, rear * 0.45, tr * 0.98, tr * 0.9),
            station(0, ty * 1.02, rear * 0.08, tr * 0.92, tr * 0.84),
        ]
        abdomen = [
            station(0, ty, 0.0, tr * 0.96, tr * 0.88),
            station(0, ty * 1.06, front * 0.22, tr * 1.05, tr * 0.96),
            station(0, ty * 1.02, front * 0.55, tr * 0.86, tr * 0.78),
            station(0, ty * 0.98, front * 0.88, tr * 0.58, tr * 0.52),
        ]
    add_organic(parts, "pelvis", None, pelvis, colors["body"], "pelvis", rough=0.66, k=20, kind="ellipse")
    add_organic(parts, "abdomen_ribcage", "pelvis", abdomen, colors["body"], "abdomen_ribcage", rough=0.62, k=22, kind="ellipse")
    if plan == "echidna":
        belly = [
            station(0, 0.030, rear * 0.2, 0.010, tr * 0.62),
            station(0, 0.026, front * 0.1, 0.012, tr * 0.7),
            station(0, 0.032, front * 0.5, 0.009, tr * 0.48),
        ]
    else:
        belly = [
            station(0, ty * 0.7, rear * 0.02, tr * 0.72, tr * 1.15),
            station(0, max(0.035 * L, ty * 0.48), front * 0.18, tr * 0.95, tr * 1.35),
            station(0, ty * 0.66, front * 0.55, tr * 0.55, tr * 0.9),
        ]
    add_organic(parts, "belly", "abdomen_ribcage", belly, colors["belly"], "belly", rough=0.55, k=22)

    neck_lift = 0.012 * L if plan == "echidna" else (0.05 * L if plan == "flying_fox" else 0.085 * L)
    neck_pts = [
        (0.0, ty * 0.98, front * 0.7),
        (0.0, ty + neck_lift * 0.45, front + 0.02 * L),
        (0.0, ty + neck_lift * 0.82, front + 0.055 * L),
        (0.0, ty + neck_lift, front + 0.09 * L),
    ]
    neck_r = max(0.0028, tr * (0.3 if plan == "echidna" else 0.4))
    prev = "abdomen_ribcage"
    for i in range(3):
        a, b = neck_pts[i], neck_pts[i + 1]
        mid = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5)
        rad = neck_r * (1.0 - 0.07 * i)
        add_organic(
            parts, f"cervical_{i + 1:02d}", prev,
            [station(*a, rad, rad * 0.9), station(*mid, rad * 0.84, rad * 0.76), station(*b, rad * 0.74, rad * 0.66)],
            colors["head"], "cervical", rough=0.56, k=22,
        )
        prev = f"cervical_{i + 1:02d}"

    head_r = max(0.0042, tr * (0.52 if plan == "echidna" else 0.82 if plan == "flying_fox" else 0.66))
    head_a = neck_pts[3]
    head_b = (0.0, head_a[1] - (0.008 * L if plan == "echidna" else 0.0), head_a[2] + max(0.018, 0.075 * L))
    head_m = (0.0, head_a[1] + head_r * 0.12, (head_a[2] + head_b[2]) * 0.5)
    add_organic(
        parts, "cranium", prev,
        [
            station(*head_a, head_r * 0.7, head_r * 0.64),
            station(*head_m, head_r, head_r * 0.9),
            station(0.0, head_b[1] + head_r * 0.04, head_b[2] - head_r * 0.2, head_r * 0.78, head_r * 0.7),
            station(*head_b, head_r * 0.46, head_r * 0.42),
        ],
        colors["head"], "cranium", rough=0.48, k=20,
    )
    snout_len = float(spec["snout_m"])
    snout_key = "beak" if plan == "echidna" else "snout"
    snout_r = max(0.0016, head_r * (0.2 if plan == "echidna" else 0.26 if plan == "bandicoot" else 0.36))
    beak_color = colors.get("beak", colors["head"])
    s0 = (0.0, head_b[1] - head_r * 0.05, head_b[2] + head_r * 0.02)
    s1 = (0.0, s0[1] - (0.01 * L if plan == "echidna" else 0.0), s0[2] + snout_len * 0.55)
    s2 = (0.0, s1[1] - (0.004 * L if plan == "echidna" else 0.0), s0[2] + snout_len)
    add_organic(
        parts, f"{snout_key}_01", "cranium",
        [
            station(*s0, snout_r, snout_r * 0.82),
            station(*s1, snout_r * 0.66, snout_r * 0.55),
            station(0.0, (s1[1] + s2[1]) * 0.5, (s1[2] + s2[2]) * 0.5, snout_r * 0.42, snout_r * 0.36),
        ],
        beak_color, "rostrum", rough=0.4, k=16,
    )
    add_organic(
        parts, f"{snout_key}_02", f"{snout_key}_01",
        [
            station(*s1, snout_r * 0.5, snout_r * 0.42),
            station(0.0, (s1[1] + s2[1]) * 0.5, (s1[2] + s2[2]) * 0.62, snout_r * 0.28, snout_r * 0.24),
            station(*s2, snout_r * 0.14, snout_r * 0.12),
        ],
        beak_color, "rostrum", rough=0.38, k=16,
    )
    jaw_a = (0.0, head_b[1] - head_r * 0.4, head_b[2] - head_r * 0.02)
    jaw_b = (0.0, jaw_a[1] - head_r * 0.04, head_b[2] + snout_len * 0.58)
    add_organic(
        parts, "mandible_jaw", "cranium",
        [
            station(*jaw_a, head_r * 0.3, head_r * 0.26),
            station(0.0, (jaw_a[1] + jaw_b[1]) * 0.5, (jaw_a[2] + jaw_b[2]) * 0.5, head_r * 0.22, head_r * 0.18),
            station(*jaw_b, head_r * 0.1, head_r * 0.09),
        ],
        beak_color, "mandible", rough=0.46, k=16,
    )
    ear_h = max(0.006, float(spec["ear_m"]) * 1.55)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        if plan != "echidna":
            base = (sign * head_r * 0.52, head_b[1] + head_r * 0.7, head_b[2] - head_r * 0.15)
            tip = (base[0] + sign * ear_h * 0.22, base[1] + ear_h, base[2] - ear_h * 0.08)
            mid = ((base[0] + tip[0]) * 0.5, base[1] + ear_h * 0.55, (base[2] + tip[2]) * 0.5)
            ear_w = max(0.002, ear_h * 0.55)
            ear_t = max(0.0007, ear_w * 0.18)
            add_organic(
                parts, f"ear_pinna_{side}", "cranium",
                [
                    station(*base, ear_t * 1.3, ear_w * 0.4),
                    station(*mid, ear_t, ear_w),
                    station(*tip, ear_t * 0.4, ear_w * 0.28),
                ],
                colors["ear"], "ear", rough=0.52, k=16,
            )
        if plan == "echidna":
            eye = max(0.0032, head_r * 0.14)
            ex = sign * max(0.008, snout_r * 1.2)
            ey = s0[1] + snout_r * 0.45
            ez = s0[2]
        else:
            eye = max(0.0035, head_r * (0.34 if plan == "flying_fox" else 0.28))
            ex = sign * head_r * 0.7
            ey = head_b[1] + head_r * 0.06
            ez = head_b[2] + head_r * 0.38
        if spec.get("spectacles"):
            add_organic(
                parts, f"spectacle_{side}", "cranium",
                [
                    station(ex, ey, ez - eye * 0.35, eye * 1.65, eye * 1.5),
                    station(ex, ey, ez, eye * 1.25, eye * 1.15),
                    station(ex, ey, ez + eye * 0.2, eye * 0.7, eye * 0.65),
                ],
                colors["spectacle"], "spectacle", rough=0.4, k=16,
            )
        add_organic(
            parts, f"eye_{side}", "cranium",
            [
                station(ex, ey, ez, eye * 0.62, eye * 0.62),
                station(ex, ey, ez + eye * 0.5, eye, eye * 0.9),
                station(ex, ey, ez + eye * 0.95, eye * 0.4, eye * 0.4),
            ],
            colors["eye"], "eye", rough=0.18, metal=0.08, k=16,
        )
    if spec.get("mantle"):
        n1, n2 = neck_pts[1], neck_pts[2]
        add_organic(
            parts, "mantle_ruff", "cervical_01",
            [
                station(0, n1[1], n1[2], head_r * 0.45, head_r * 0.85),
                station(0, (n1[1] + n2[1]) * 0.5 + head_r * 0.15, (n1[2] + n2[2]) * 0.5, head_r * 0.75, head_r * 1.2),
                station(0, n2[1] + head_r * 0.08, n2[2], head_r * 0.4, head_r * 0.75),
            ],
            colors["mantle"], "mantle", rough=0.58, k=22, kind="scallop", lobes=8, amplitude=0.1,
        )

    origin = pelvis[0][0]
    root_rx = float(pelvis[0][1]) * 0.92
    root_ry = float(pelvis[0][2]) * 0.92
    nseg = int(spec["tail_segments"])
    step = max(float(tail_m), 0.014) / nseg
    radius = max(0.002, tr * 0.26 * float(spec.get("bushy", 1.0)))
    pts = [origin]
    for i in range(nseg):
        t = (i + 1) / float(nseg)
        ang = float(spec["curl"]) * t
        prevp = pts[-1]
        ny = max(0.025 * L, prevp[1] + math.sin(ang) * step * 0.75)
        nz = prevp[2] - math.cos(min(ang, 1.4)) * step
        nx = math.sin(ang * 1.15) * radius * 0.65
        pts.append((nx, ny, nz))
    prev = "pelvis"
    flat = bool(spec.get("flatten_tail"))
    for i in range(nseg):
        key = f"caudal_{i + 1:02d}"
        col = colors["tail_tip"] if i >= nseg - 2 else colors["tail"]
        rad = radius * (1.0 - 0.5 * (i / max(nseg - 1, 1)))
        a, b = pts[i], pts[i + 1]
        mid = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5)
        if i == 0:
            spine = [
                station(*a, root_rx, root_ry),
                station(*mid, max(rad, root_rx * 0.42), max(rad * 0.9, root_ry * 0.38)),
                station(*b, max(0.001, rad * 0.72), max(0.001, rad * 0.64)),
            ]
        elif flat:
            spine = [
                station(*a, max(0.0011, rad * 0.25), rad * 1.55),
                station(*mid, max(0.0009, rad * 0.18), rad * 1.3),
                station(*b, max(0.0007, rad * 0.12), rad * 0.85),
            ]
        else:
            spine = [
                station(*a, rad, rad * 0.9),
                station(*mid, rad * 0.78, rad * 0.72),
                station(*b, max(0.001, rad * 0.48), max(0.001, rad * 0.44)),
            ]
        bush = float(spec.get("bushy", 1.0))
        add_organic(parts, key, prev, spine, col, "caudal", rough=0.72 if bush > 1.2 else 0.58, k=22)
        prev = key
        if spec.get("spots") and i % 2 == 0:
            spot_r = max(0.0025, rad * 0.45)
            p = pts[i + 1]
            add_organic(
                parts, f"tail_spot_{i + 1:02d}", key,
                [
                    station(p[0], p[1] + spot_r * 0.2, p[2], spot_r * 0.35, spot_r * 0.55),
                    station(p[0], p[1] + spot_r * 0.9, p[2], spot_r * 0.6, spot_r * 0.85),
                    station(p[0], p[1] + spot_r * 1.35, p[2], spot_r * 0.22, spot_r * 0.3),
                ],
                colors["spot"], "spot", rough=0.42, k=16,
            )

    for side, sign in (("l", -1.0), ("r", 1.0)):
        if plan == "flying_fox":
            add_fox_wing(parts, ctx, sign, side)
            add_quad_limb(parts, ctx, sign, side, "hind")
        else:
            fore = add_quad_limb(parts, ctx, sign, side, "fore")
            hind = add_quad_limb(parts, ctx, sign, side, "hind")
            if spec.get("claws"):
                feet = [(fore, "fore", f"manus_paw_{side}")]
                if plan == "echidna":
                    feet.append((hind, "hind", f"pes_paw_{side}"))
                claw_rgb = colors.get("claw", colors.get("beak", colors["limb"]))
                for foot, limb_name, parent_name in feet:
                    for ci in range(5):
                        spread = (ci - 2) * foot["ry"] * (0.46 if plan == "echidna" else 0.38)
                        if limb_name == "fore":
                            name = f"claw_fore_{side}" if ci == 2 else f"claw_fore_{side}_{ci}"
                        else:
                            name = f"claw_hind_{side}" if ci == 2 else f"claw_hind_{side}_{ci}"
                        if plan == "echidna":
                            base = (foot["x"] + spread, 0.007, foot["z"] - foot["len"] * 0.04)
                            tip = (foot["x"] + spread * 0.2, 0.003, foot["z"] + foot["len"] * 0.34)
                            claw_spine = [
                                station(*base, 0.0035, max(0.004, foot["ry"] * 0.2)),
                                station(*tip, 0.0016, max(0.003, foot["ry"] * 0.12)),
                            ]
                        else:
                            base = (foot["x"] + spread, foot["y"] + foot["rx"] * 0.8, foot["z"] - foot["len"] * 0.02)
                            tip = (foot["x"] + spread * 1.04, foot["y"] * 1.05, foot["z"] + foot["len"] * 0.22)
                            claw_spine = [
                                station(*base, foot["rx"] * 0.32, foot["ry"] * 0.14),
                                station(*tip, foot["rx"] * 0.07, foot["ry"] * 0.04),
                            ]
                        add_organic(
                            parts, name, parent_name, claw_spine,
                            claw_rgb, "claw", rough=0.32, metal=0.08, k=16,
                        )
            if spec.get("webbed"):
                add_organic(
                    parts, f"pes_web_{side}", f"pes_paw_{side}",
                    [
                        station(hind["x"], hind["y"] * 1.8, hind["z"] - hind["len"] * 0.15, max(0.0008, hind["rx"] * 0.3), hind["ry"] * 0.85),
                        station(hind["x"], hind["y"] * 1.5, hind["z"] + hind["len"] * 0.2, max(0.0007, hind["rx"] * 0.18), hind["ry"] * 1.25),
                        station(hind["x"], hind["y"] * 1.35, hind["z"] + hind["len"] * 0.42, max(0.0006, hind["rx"] * 0.12), hind["ry"] * 0.6),
                    ],
                    colors["limb"], "web", rough=0.46, k=16, kind="scallop", lobes=5, amplitude=0.12,
                )

    reach = float(spec.get("membrane_m") or 0.0)
    if reach > 0.0 and plan == "glider":
        # Path runs fore-aft so the cross-section width is lateral and the sheet stays thin.
        for side, sign in (("l", -1.0), ("r", 1.0)):
            y_hi = ty * 0.98
            y_lo = max(0.04 * L, ty * 0.45)
            z_a = ctx["z_shoulder"]
            z_b = ctx["z_hip"]
            z_m = (z_a + z_b) * 0.5
            thick = max(0.0013, 0.007 * L)
            x_root = sign * tr * 0.45
            x_out = sign * (tr * 0.35 + reach * 0.72)
            membrane = [
                station(x_root, y_hi, z_a, thick, reach * 0.18),
                station(x_out, (y_hi * 0.65 + y_lo * 0.35), z_m + (z_a - z_b) * 0.05, thick * 0.75, reach * 0.42),
                station(x_root * 0.8, y_lo, z_b, thick * 0.6, reach * 0.2),
            ]
            add_organic(
                parts, f"patagium_{side}", "abdomen_ribcage", membrane, colors["membrane"], "patagium",
                rough=0.7, k=20, kind="scallop", lobes=5, amplitude=0.1,
            )

    if spec.get('spines'):
        # Low dorsal mantle in the body fur, not a tan brick. Quills root on its vertices.
        z_mantle0 = rear * 0.55
        z_mantle1 = front * 0.55
        cap = []
        for t in (0.04, 0.18, 0.32, 0.46, 0.60, 0.74, 0.88, 0.98):
            dome = math.sin(math.pi * min(1.0, t)) ** 0.8
            z = z_mantle0 + (z_mantle1 - z_mantle0) * t
            cap.append(station(0.0, 0.072 + 0.018 * dome, z, 0.018 + 0.020 * dome, tr * (0.55 + 0.85 * dome)))
        add_organic(
            parts, 'spine_carapace', 'abdomen_ribcage', cap,
            colors['body'], 'spine_field', rough=0.72, k=22, kind='ellipse',
        )
        shaft_c = (0.93, 0.86, 0.62)
        tip_c = (0.08, 0.07, 0.06)
        sections = parts[-1][3]
        candidates = []
        for ring in sections:
            cy = sum(pt[1] for pt in ring) / len(ring)
            cx = sum(pt[0] for pt in ring) / len(ring)
            cz = sum(pt[2] for pt in ring) / len(ring)
            count = len(ring)
            for index, pt in enumerate(ring):
                nxt = ring[(index + 1) % count]
                for sample in (pt, [(pt[axis] + nxt[axis]) * 0.5 for axis in range(3)]):
                    if sample[1] < cy - 0.001:
                        continue
                    outward = (sample[0] - cx, sample[1] - cy, sample[2] - cz)
                    mag = math.sqrt(outward[0] ** 2 + outward[1] ** 2 + outward[2] ** 2) or 1.0
                    direction = (outward[0] / mag, outward[1] / mag, outward[2] / mag)
                    if direction[1] < -0.05:
                        continue
                    candidates.append((tuple(round(v, 5) for v in sample), direction))
        if len(candidates) < 130:
            raise RuntimeError(f'echidna mantle has only {len(candidates)} quill roots')
        picked = candidates[:140]
        groups = [picked[i:i + 5] for i in range(0, 130, 5)]
        placed = 0
        for group_index, group in enumerate(groups):
            sx = sum(item[1][0] for item in group)
            sy = sum(item[1][1] for item in group)
            sz = sum(item[1][2] for item in group)
            mag = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
            direction = (sx / mag, sy / mag, sz / mag)
            reach = max(0.034, 0.16 * L) * (0.75 + 0.35 * direction[1])
            base_r = max(0.0014, 0.0045 * L)
            shaft_proto = loft_sections(
                [
                    station(0.0, 0.0, 0.0, base_r, base_r * 0.72),
                    station(direction[0] * reach * 0.42, direction[1] * reach * 0.42, direction[2] * reach * 0.42, base_r * 0.55, base_r * 0.4),
                    station(direction[0] * reach * 0.78, direction[1] * reach * 0.78, direction[2] * reach * 0.78, base_r * 0.22, base_r * 0.16),
                ],
                k=16, kind='ellipse', frame='lateral', collar_frac=0.18,
            )
            tip_proto = loft_sections(
                [
                    station(direction[0] * reach * 0.68, direction[1] * reach * 0.68, direction[2] * reach * 0.68, base_r * 0.28, base_r * 0.2),
                    station(direction[0] * reach * 0.88, direction[1] * reach * 0.88, direction[2] * reach * 0.88, base_r * 0.12, base_r * 0.09),
                    station(direction[0] * reach, direction[1] * reach, direction[2] * reach, base_r * 0.04, base_r * 0.03),
                ],
                k=16, kind='ellipse', frame='lateral', collar_frac=0.18,
            )
            points = [item[0] for item in group]
            shaft_key = 'spine_shafts' if group_index == 0 else f'spine_shaft_{group_index}'
            tip_key = 'spine_tips' if group_index == 0 else f'spine_tip_{group_index}'
            parts.append((shaft_key, 'spine_carapace', 'instances', (shaft_proto, points), shaft_c, 0.48, 0.04, 'spine'))
            parts.append((tip_key, shaft_key, 'instances', (tip_proto, points), tip_c, 0.42, 0.05, 'spine'))
            placed += len(points)
        if placed < 130:
            raise RuntimeError(f'echidna spine mantle has {placed} quills')



    if spec.get("spots"):
        for i, (fx, fz) in enumerate(((-0.72, -0.12), (0.78, 0.08), (-0.32, 0.38), (0.58, 0.4), (0.08, -0.02), (-0.82, 0.2))):
            sx = fx * tr
            sz = fz * (front - rear) * 0.42
            sy = ty + tr * (0.9 if abs(fx) < 0.45 else 0.2)
            s = max(0.01, 0.11 * L)
            add_organic(
                parts, f"spot_{i + 1:02d}", "abdomen_ribcage",
                [
                    station(sx, sy, sz, s * 0.3, s * 0.5),
                    station(sx, sy + s * 0.4, sz, s * 0.5, s * 0.75),
                    station(sx, sy + s * 0.65, sz, s * 0.22, s * 0.32),
                ],
                colors["spot"], "spot", rough=0.4, k=16,
            )
    if spec.get("stripe"):
        add_organic(
            parts, "dorsal_stripe", "abdomen_ribcage",
            [
                station(0, ty + tr * 1.02, rear * 0.3, tr * 0.07, tr * 0.14),
                station(0, ty + tr * 1.12, front * 0.15, tr * 0.06, tr * 0.12),
                station(0, ty + tr * 0.95, front * 0.7, tr * 0.045, tr * 0.09),
            ],
            colors["stripe"], "stripe", rough=0.48, k=16,
        )
    return parts


def assert_planted(slug, parts):
    scored = sorted((part_bounds(part)[2], part[0]) for part in parts)
    floor = scored[0][0]
    planted = [name for y, name in scored if y <= floor + 0.002]
    if not any(any(token in name for token in FOOT_TOKENS) for name in planted):
        raise RuntimeError(f"{slug} ground contact is {planted}, not a paw; lowest {scored[:8]}")
    if floor > 0.004 or floor < -0.001:
        raise RuntimeError(f"{slug} ground contact y={floor}")


def validate_parts(spec, parts):
    keys = [part[0] for part in parts]
    if len(keys) != len(set(keys)):
        raise RuntimeError(f"{spec['slug']} duplicate part keys")
    index = {key: i for i, key in enumerate(keys)}
    roots = [part for part in parts if part[1] is None]
    if len(roots) != 1 or roots[0][0] != "pelvis":
        raise RuntimeError(f"{spec['slug']} root is not pelvis")
    for part in parts:
        parent = part[1]
        if parent is None:
            continue
        if parent not in index or index[parent] >= index[part[0]]:
            raise RuntimeError(f"{spec['slug']} parent order broken at {part[0]}")
    cervical = [key for key in keys if key.startswith("cervical_")]
    if len(cervical) < 3:
        raise RuntimeError(f"{spec['slug']} cervical count {len(cervical)}")
    caudal = [key for key in keys if key.startswith("caudal_")]
    if len(caudal) < 3:
        raise RuntimeError(f"{spec['slug']} caudal count {len(caudal)}")
    required = [
        "abdomen_ribcage",
        "cranium",
        "mandible_jaw",
        "humerus_l",
        "radius_l",
        "carpus_l",
        "femur_l",
        "tibia_l",
        "tarsus_l",
        "pes_paw_l",
        "pes_paw_r",
    ]
    if spec["plan"] == "echidna":
        required += ["beak_02", "spine_shafts", "spine_tips", "claw_fore_l", "spine_carapace"]
        quills = 0
        for part in parts:
            if part[0] == "spine_shafts" or part[0].startswith("spine_shaft_"):
                quills += len(part[3][1])
        if quills < 130:
            raise RuntimeError(f"{spec['slug']} has {quills} spines; need >= 130")
    else:
        required += ["snout_02", "ear_pinna_l", "ear_pinna_r"]
    if spec["plan"] != "flying_fox":
        required += ["manus_paw_l", "manus_paw_r", "scapula_l"]
    else:
        required += ["digit3_l", "digit5_l", "wing_membrane_prox_l", "wing_membrane_dist_l", "pollex_l", "scapula_l"]
    if spec["plan"] == "glider":
        required += ["patagium_l", "patagium_r"]
    if spec.get("spots"):
        required.append("spot_01")
    if spec.get("stripe"):
        required.append("dorsal_stripe")
    if spec.get("webbed"):
        required += ["pes_web_l", "pes_web_r"]
    if spec.get("spectacles"):
        required += ["spectacle_l", "spectacle_r"]
    if spec.get("mantle"):
        required.append("mantle_ruff")
    for name in required:
        if name not in index:
            raise RuntimeError(f"{spec['slug']} missing {name}")
    for part in parts:
        if len(sections_for(part)) < 2:
            raise RuntimeError(f"{spec['slug']} {part[0]} has fewer than 2 rings")
    assert_planted(spec["slug"], parts)


def swing_for(key):
    if key.startswith("cervical") or key.startswith("caudal"):
        return 0.95
    if any(tok in key for tok in ("humerus", "femur", "radius", "tibia", "digit", "patagium", "membrane")):
        return 0.75
    if any(tok in key for tok in ("ear", "mandible", "beak", "snout", "jaw")):
        return 0.55
    if "spine" in key:
        return 0.22
    return 0.35


def taxon(
    slug,
    title,
    plan,
    blurb,
    hz,
    lat,
    lon,
    elev,
    clips,
    triggers,
    colors,
    **opts,
):
    morphs = ["respiratory_ribcage", "sniff", "ear_perk", "pouch"]
    morphs.extend(opts.pop("extra_morphs", []))
    full_triggers = list(triggers)
    for name in ("trigger_proximity_wake", "trigger_inspect_specimen", "trigger_nocturnal_forage"):
        if name not in full_triggers:
            full_triggers.append(name)
    row = {
        "slug": slug,
        "title": title,
        "plan": plan,
        "blurb": blurb,
        "hz": hz,
        "lat": lat,
        "lon": lon,
        "elev": elev,
        "clips": clips,
        "triggers": full_triggers,
        "morphs": morphs,
        "colors": colors,
        "snout_m": 0.04,
        "ear_m": 0.03,
        "curl": 0.4,
        "bushy": 1.0,
        "tail_segments": 5,
        "flatten_tail": False,
        "membrane_m": 0.0,
        "hind_scale": 1.0,
        "spines": False,
        "spots": False,
        "stripe": False,
        "mantle": False,
        "spectacles": False,
        "webbed": False,
        "claws": False,
    }
    row.update(opts)
    return row


CATALOG = [
    taxon(
        "tachyglossus-aculeatus",
        "Short-beaked Echidna",
        "echidna",
        "Low monotreme with a straw-coloured keratinous spine carapace, tubular beak, and digging claws. Rest pose shows the spines and beak; EchidnaDefensiveCurlAndDig is the curl clip.",
        (160.0, 420.0),
        -35.6,
        148.8,
        900.0,
        ["EchidnaDefensiveCurlAndDig", "rest_alert", "locomote_walk", "forage_ant_probe"],
        ["trigger_defensive_curl", "trigger_dig_forage"],
        {
            "body": (0.22, 0.15, 0.10),
            "belly": (0.15, 0.10, 0.07),
            "head": (0.20, 0.14, 0.10),
            "ear": (0.20, 0.14, 0.10),
            "eye": (0.04, 0.03, 0.03),
            "tail": (0.18, 0.12, 0.08),
            "tail_tip": (0.12, 0.08, 0.06),
            "limb": (0.20, 0.13, 0.09),
            "beak": (0.16, 0.13, 0.12),
            "claw": (0.10, 0.08, 0.06),
            "spine": (0.93, 0.86, 0.62),
        },
        snout_m=0.12,
        ear_m=0.028,
        curl=0.15,
        bushy=0.45,
        tail_segments=3,
        tail_m=0.04,
        spines=True,
        claws=True,
        hind_scale=1.05,
        extra_morphs=["spine_erect"],
    ),
    taxon(
        "trichosurus-vulpecula",
        "Common Brushtail Possum",
        "possum",
        "Silver-grey arboreal possum with pink ears and a black bushy prehensile tail that rises behind the body.",
        (700.0, 2200.0),
        -35.3,
        149.1,
        570.0,
        ["rest_alert", "arboreal_climb", "prehensile_tail_wrap", "nocturnal_forage"],
        ["trigger_prehensile_tail_wrap"],
        {
            "body": (0.50, 0.48, 0.44),
            "belly": (0.88, 0.80, 0.64),
            "head": (0.42, 0.38, 0.34),
            "ear": (0.74, 0.48, 0.42),
            "eye": (0.08, 0.05, 0.03),
            "tail": (0.14, 0.11, 0.09),
            "tail_tip": (0.08, 0.06, 0.05),
            "limb": (0.40, 0.36, 0.32),
        },
        snout_m=0.045,
        ear_m=0.055,
        curl=1.2,
        bushy=1.75,
        hind_scale=1.0,
    ),
    taxon(
        "pseudocheirus-peregrinus",
        "Common Ringtail Possum",
        "possum",
        "Grey-brown ringtail with a tapered prehensile tail curled into a pale-tipped hook.",
        (900.0, 2600.0),
        -37.6,
        145.4,
        80.0,
        ["rest_alert", "arboreal_climb", "prehensile_tail_wrap", "nocturnal_forage"],
        ["trigger_prehensile_tail_wrap"],
        {
            "body": (0.42, 0.36, 0.30),
            "belly": (0.96, 0.93, 0.84),
            "head": (0.36, 0.32, 0.26),
            "ear": (0.90, 0.28, 0.32),
            "eye": (0.02, 0.02, 0.02),
            "tail": (0.40, 0.34, 0.28),
            "tail_tip": (0.98, 0.98, 0.94),
            "limb": (0.10, 0.08, 0.07),
        },
        snout_m=0.04,
        ear_m=0.042,
        curl=2.45,
        bushy=0.7,
        hind_scale=1.0,
    ),
    taxon(
        "petaurus-breviceps",
        "Sugar Glider",
        "glider",
        "Small glider with a dark dorsal stripe, pale belly, and wrist-to-ankle patagium held out to the side.",
        (1400.0, 4200.0),
        -33.7,
        151.1,
        40.0,
        ["PatagiumTreeLaunchGlide", "rest_alert", "arboreal_climb", "nocturnal_forage"],
        ["trigger_patagium_glide"],
        {
            "body": (0.58, 0.60, 0.62),
            "belly": (0.92, 0.88, 0.78),
            "head": (0.52, 0.54, 0.56),
            "ear": (0.72, 0.50, 0.46),
            "eye": (0.08, 0.05, 0.03),
            "tail": (0.55, 0.57, 0.58),
            "tail_tip": (0.08, 0.08, 0.09),
            "limb": (0.48, 0.46, 0.44),
            "membrane": (0.80, 0.70, 0.58),
            "stripe": (0.06, 0.06, 0.07),
        },
        snout_m=0.02,
        ear_m=0.028,
        curl=0.65,
        bushy=1.15,
        membrane_m=0.12,
        stripe=True,
        extra_morphs=["patagium_billow"],
    ),
    taxon(
        "petauroides-volans",
        "Greater Glider",
        "glider",
        "Charcoal greater glider with a long fluffy tail and elbow-to-ankle patagium spread beside the torso.",
        (500.0, 1400.0),
        -37.0,
        148.8,
        700.0,
        ["PatagiumTreeLaunchGlide", "rest_alert", "arboreal_climb", "nocturnal_forage"],
        ["trigger_patagium_glide"],
        {
            "body": (0.18, 0.18, 0.20),
            "belly": (0.96, 0.94, 0.88),
            "head": (0.16, 0.16, 0.17),
            "ear": (0.90, 0.30, 0.28),
            "eye": (0.95, 0.72, 0.15),
            "tail": (0.22, 0.22, 0.24),
            "tail_tip": (0.98, 0.96, 0.90),
            "limb": (0.55, 0.22, 0.16),
            "membrane": (0.86, 0.66, 0.40),
        },
        snout_m=0.035,
        ear_m=0.04,
        curl=0.75,
        bushy=1.65,
        membrane_m=0.2,
        extra_morphs=["patagium_billow"],
    ),
    taxon(
        "dasyurus-maculatus",
        "Spotted-tailed Quoll",
        "quoll",
        "Rufous spotted-tailed quoll with white spots on the flanks and along the long tail.",
        (400.0, 1600.0),
        -36.4,
        148.6,
        900.0,
        ["rest_alert", "nocturnal_stalk", "locomote_walk", "forage"],
        ["trigger_stalk"],
        {
            "body": (0.64, 0.32, 0.16),
            "belly": (0.97, 0.95, 0.90),
            "head": (0.56, 0.28, 0.14),
            "ear": (0.93, 0.20, 0.34),
            "eye": (0.08, 0.05, 0.03),
            "tail": (0.10, 0.06, 0.04),
            "tail_tip": (0.96, 0.94, 0.88),
            "limb": (0.12, 0.07, 0.05),
            "spot": (0.96, 0.94, 0.90),
        },
        snout_m=0.05,
        ear_m=0.058,
        curl=0.28,
        bushy=0.95,
        spots=True,
    ),
    taxon(
        "antechinus-agilis",
        "Agile Antechinus",
        "antechinus",
        "Mouse-sized dasyurid with a pointed snout, large ears, and a tail about as long as the head and body.",
        (3500.0, 8000.0),
        -37.5,
        145.3,
        200.0,
        ["rest_alert", "locomote_walk", "nocturnal_forage", "vocalize"],
        ["trigger_inspect_specimen"],
        {
            "body": (0.40, 0.33, 0.26),
            "belly": (0.97, 0.94, 0.86),
            "head": (0.34, 0.28, 0.22),
            "ear": (0.92, 0.26, 0.30),
            "eye": (0.02, 0.02, 0.02),
            "tail": (0.32, 0.26, 0.20),
            "tail_tip": (0.05, 0.04, 0.04),
            "limb": (0.36, 0.30, 0.24),
        },
        snout_m=0.018,
        ear_m=0.02,
        curl=0.5,
        bushy=0.55,
        hind_scale=0.85,
    ),
    taxon(
        "perameles-nasuta",
        "Long-nosed Bandicoot",
        "bandicoot",
        "Bandicoot with an elongated pink-brown snout, pointed ears, a short thin tail, and long hind feet.",
        (500.0, 1800.0),
        -33.7,
        151.2,
        30.0,
        ["rest_alert", "dig_forage", "bound_hop", "nocturnal_forage"],
        ["trigger_dig_forage"],
        {
            "body": (0.44, 0.36, 0.28),
            "belly": (0.97, 0.94, 0.86),
            "head": (0.40, 0.32, 0.24),
            "ear": (0.92, 0.28, 0.30),
            "eye": (0.07, 0.05, 0.03),
            "tail": (0.36, 0.30, 0.24),
            "tail_tip": (0.32, 0.26, 0.20),
            "limb": (0.12, 0.09, 0.07),
            "beak": (0.66, 0.46, 0.38),
        },
        snout_m=0.1,
        ear_m=0.048,
        curl=0.18,
        bushy=0.42,
        tail_segments=4,
        hind_scale=2.5,
    ),
    taxon(
        "hydromys-chrysogaster",
        "Rakali",
        "rakali",
        "Water-rat with a golden belly, broad webbed hind feet, and a flattened rudder tail ending in a white tip.",
        (600.0, 2000.0),
        -35.3,
        149.1,
        556.0,
        ["RiverSwimDive", "rest_alert", "bank_forage", "swim_paddle"],
        ["trigger_river_swim_dive"],
        {
            "body": (0.40, 0.28, 0.12),
            "belly": (0.95, 0.94, 0.91),
            "head": (0.90, 0.24, 0.34),
            "ear": (0.93, 0.20, 0.34),
            "eye": (0.06, 0.04, 0.03),
            "tail": (0.97, 0.96, 0.92),
            "tail_tip": (0.97, 0.96, 0.92),
            "limb": (0.08, 0.06, 0.05),
        },
        snout_m=0.035,
        ear_m=0.045,
        curl=0.12,
        bushy=1.35,
        flatten_tail=True,
        webbed=True,
        hind_scale=1.85,
    ),
    taxon(
        "pteropus-poliocephalus",
        "Grey-headed Flying-fox",
        "flying_fox",
        "Large fruit bat with a grey head, orange mantle, fox-like muzzle, and spread membranous wings on elongated digits.",
        (900.0, 3500.0),
        -33.8,
        151.2,
        20.0,
        ["InvertedBranchRoostWrap", "DuskFlyoutWingbeat", "rest_alert", "forage_blossom"],
        ["trigger_inverted_roost", "trigger_dusk_flyout"],
        {
            "body": (0.14, 0.12, 0.11),
            "belly": (0.22, 0.16, 0.12),
            "head": (0.64, 0.64, 0.60),
            "ear": (0.20, 0.14, 0.12),
            "eye": (0.58, 0.34, 0.08),
            "tail": (0.12, 0.10, 0.09),
            "tail_tip": (0.10, 0.08, 0.07),
            "limb": (0.16, 0.12, 0.10),
            "membrane": (0.09, 0.07, 0.06),
            "mantle": (0.80, 0.40, 0.14),
        },
        snout_m=0.045,
        ear_m=0.035,
        curl=0.1,
        bushy=0.35,
        tail_segments=3,
        tail_m=0.04,
        hind_scale=0.75,
        mantle=True,
        extra_morphs=["wing_camber"],
    ),
    taxon(
        "pteropus-conspicillatus",
        "Spectacled Flying-fox",
        "flying_fox",
        "Dark flying-fox with pale spectacle rings around the eyes, a buff shoulder wash, and spread chiropteran wings.",
        (1100.0, 4000.0),
        -16.8,
        145.6,
        40.0,
        ["InvertedBranchRoostWrap", "DuskFlyoutWingbeat", "rest_alert", "forage_blossom"],
        ["trigger_inverted_roost", "trigger_dusk_flyout"],
        {
            "body": (0.08, 0.07, 0.07),
            "belly": (0.16, 0.12, 0.09),
            "head": (0.86, 0.84, 0.76),
            "ear": (0.12, 0.09, 0.08),
            "eye": (0.62, 0.36, 0.10),
            "tail": (0.08, 0.07, 0.06),
            "tail_tip": (0.10, 0.08, 0.07),
            "limb": (0.55, 0.28, 0.12),
            "membrane": (0.16, 0.22, 0.52),
            "mantle": (0.95, 0.55, 0.10),
            "spectacle": (0.98, 0.92, 0.45),
        },
        snout_m=0.042,
        ear_m=0.032,
        curl=0.1,
        bushy=0.35,
        tail_segments=3,
        tail_m=0.035,
        hind_scale=0.75,
        mantle=True,
        spectacles=True,
        extra_morphs=["wing_camber"],
    ),
]


def reference_lengths(spec, trait):
    dims = trait["dimensions_si"]
    length = float(dims.get("head_body_length_m") or dims.get("adult_body_length_m") or dims["primary_extent_m"])
    if spec.get("tail_m") is not None:
        tail = float(spec["tail_m"])
    else:
        tail = float(dims.get("tail_length_m") or length * 0.25)
    span = float(dims.get("forearm_wingspan_m") or spec.get("membrane_m") or length * 0.5)
    if spec["plan"] == "glider":
        span = length + 2.0 * float(spec.get("membrane_m") or 0.0)
    return length, tail, span


def weld_organic(parts, limit=0.009):
    """Pull one child vertex onto its parent so tail roots and limbs cannot float."""
    by = {part[0]: part for part in parts}
    welded = []
    for part in parts:
        parent = part[1]
        if part[2] != "organic" or not parent or parent not in by or by[parent][2] != "organic":
            welded.append(part)
            continue
        sections = [[list(pt) for pt in ring] for ring in part[3]]
        parent_pts = [tuple(pt) for ring in by[parent][3] for pt in ring]
        best = None
        for ri, ring in enumerate(sections):
            for pi, point in enumerate(ring):
                for host in parent_pts:
                    dist2 = (point[0] - host[0]) ** 2 + (point[1] - host[1]) ** 2 + (point[2] - host[2]) ** 2
                    if best is None or dist2 < best[0]:
                        best = (dist2, ri, pi, host)
        if best and best[0] > limit * limit:
            _dist, ri, pi, host = best
            sections[ri][pi] = [host[0], max(0.0, host[1]), host[2]]
            part = (part[0], part[1], part[2], sections, part[4], part[5], part[6], part[7])
        by[part[0]] = part
        welded.append(part)
    return welded


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    dims = trait["dimensions_si"]
    length, tail_m, span = reference_lengths(spec, trait)
    mass = float(dims["adult_mass_kg"])
    parts = build_parts(spec, length, tail_m, span)
    parts, raised = enforce_plantar(parts)
    parts = lift_to_ground(parts)
    parts = weld_organic(parts)
    validate_parts(spec, parts)
    names = trait["identifiers"]["ala_namematching"]
    rig_parts = [
        part for part in parts
        if not part[0].startswith("spine_shaft") and not part[0].startswith("spine_tip")
    ]
    index = {part[0]: i for i, part in enumerate(rig_parts)}
    share = max(mass / max(len(rig_parts), 1), 1e-6)
    joints = []
    for part in rig_parts:
        key = part[0]
        parent = part[1]
        if parent is not None and parent not in index:
            raise RuntimeError(f"{spec['slug']} joint parent {parent} is not in the rig")
        joints.append((key, None if parent is None else index[parent], swing_for(key), bone_len(part), share))
    if len(joints) > 128:
        raise RuntimeError(f"{spec['slug']} rig has {len(joints)} joints; skin limit is 128")
    foot_l = centroid(next(part for part in parts if part[0] == "pes_paw_l"))
    foot_r = centroid(next(part for part in parts if part[0] == "pes_paw_r"))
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
        "tail_m": tail_m,
        "span_m": span,
        "tint": spec["colors"]["body"],
        "seed": 22000 + sum(ord(ch) for ch in spec["slug"]),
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
        "buoyancy": 0.97 if spec["plan"] == "rakali" else 1.05,
        "raised": raised,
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
        f"// TW-22 biosphere mammal. plan={model['plan']}. Paw contact y=0. +Y up, +Z forward.",
        "// 16..22-point tangent-framed cubic lofts, samples 3, 20% joint collars.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    mesh_var = {}
    for part in model["parts"]:
        key = part[0]
        if part[2] == "instances":
            sections, points = part[3]
            body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in sections) + "]"
            point_body = "[" + ",".join(vibe_vec(p) for p in points) + "]"
            lines.append(
                f'let m_{key}_proto = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:2,caps:true}});'
            )
            lines.append(
                f'let m_{key}_inst = capability.invoke("hypermedia.manifold.instance_on_points", {{prototype:m_{key}_proto,points:{point_body},scale:1.0}});'
            )
            lines.append(
                f'let m_{key} = capability.invoke("hypermedia.manifold.realize_instances", {{instances:m_{key}_inst}});'
            )
            mesh_var[key] = f"m_{key}"
        elif part[2] == "bundle":
            acc = None
            for index, secs in enumerate(part[3]):
                body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
                leaf = f"m_{key}_{index}"
                lines.append(
                    f'let {leaf} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:2,caps:true}});'
                )
                if acc is None:
                    acc = leaf
                else:
                    folded = f"u_{key}_{index}"
                    lines.append(
                        f'let {folded} = capability.invoke("hypermedia.manifold.boolean_3d", {{a:{acc},b:{leaf},op:"union"}});'
                    )
                    acc = folded
            mesh_var[key] = acc
        else:
            secs = sections_for(part)
            body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
            samples = 2 if key.startswith("spine_shaft") or key.startswith("spine_tip") else 3
            lines.append(
                f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:{samples},caps:true}});'
            )
            mesh_var[key] = f"m_{key}"
    part_bits = []
    for part in model["parts"]:
        key, parent, _kind, _geom, rgb, rough, metal, _semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:{mesh_var[key]},semantic_id:"UBERON:0000026#{key}",'
            f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    if model["plan"] == "echidna":
        lines.append(
            'let frame_mesh = capability.invoke("hypermedia.manifold.simplify", '
            '{ mesh: assembly.mesh, mode: "decimate", target_triangles: 16000, max_error: 0.0035 });'
        )
    else:
        lines.append("let frame_mesh = assembly.mesh;")
    tint = model["tint"]
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 512, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.004,",
        "    bands: [8, 3], band_strength: 0.32, roughness: 0.58, metallic: 0.020000",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.580000, metallic: 0.020000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:210"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f"source: pbr_base, joints: [{','.join(joint_bits)}]}});"
    )
    bind_bits = []
    rig_parts = [
        part for part in model["parts"]
        if not part[0].startswith("spine_shaft") and not part[0].startswith("spine_tip")
    ]
    for part, joint in zip(rig_parts, model["joints"]):
        name = joint[0]
        cx, cy, cz = centroid(part)
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[{n(cx)},{n(max(0.0, cy))},{n(cz)}],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    falloff = max(0.003, model["body_m"] * 0.16)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#pelvis", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.00015, model["body_m"] * 0.012)
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index % 2 == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[{n(delta * 0.25)},{n(sign * delta * 0.3)},{n(delta * 0.2)}]}}]"
            "}"
        )
    spring = max(0.01, min(model["mass"] * 0.05, 0.4))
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
            'capability_iri:"https://ecopunk.org/ontology/biosphere#MammalAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        "        length_m: [0.040000, 2.500000],",
        "        width_m: [0.020000, 2.500000],",
        "        height_m: [0.015000, 1.500000],",
        "        mass_kg: [0.001000, 12.000000]",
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
        "        { age_days: 40.0, stage: 1, crown_scale: 0.65, trunk_scale: 0.65, lai_multiplier: 0.45 },",
        "        { age_days: 365.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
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
        f'        graph_iri: "{entity}#socket_paw_plant_socket_snout_forage_socket_tail_or_patagium_socket_gaze",',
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
    scale = max(model["body_m"], model["span_m"], 0.05)
    fl = model["foot_l"]
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.08)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.02, scale * 0.08))}, inv_mass: 0.0 }},',
        f'        {{ id: "torso", position: [0.0, {n(height * 0.45)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.015, width * 0.12))}, inv_mass: {n(1.0 / max(model["mass"], 0.05))} }}',
        "    ],",
        "    area_override: { bounds_min: [-2.0, -0.5, -2.0], bounds_max: [2.0, 2.0, 2.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.4, wind: [0.2, 0.0, 0.05] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.45",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.45, value: [0.0, {n(min(0.2, scale * 0.05))}, 0.0] }},",
        "        { time: 1.1, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.1, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(max(0.04, height * 0.35))}, 0.0], target: [{n(fl[0])}, 0.0, {n(fl[2])}], pole: [0.0, {n(max(0.06, height * 0.45))}, -0.04],",
        f"    upper_length: {n(max(0.015, height * 0.22))}, lower_length: {n(max(0.015, height * 0.2))}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0006, 0.0012], curr_rotation: [0.0, 0.015, 0.0, 0.9999], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1600, max_error: 0.004 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 480, max_error: 0.012 });',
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
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.12, falloff: "gaussian" }]',
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-scale * 0.25)}, 0.0, {n(-scale * 0.25)}], voxel_size: {n(max(0.015, scale * 0.2))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(height * 0.5)}, 0.0], e_amplitude: [3.5, 2.2, 2.6],",
        "        wavelength_nm: 580.0, phase: 0.04, stokes: [0.06, 0.01, 0.015]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 18.0, mu_r: 1.0, conductivity_s_per_m: 0.35, model: "pelage_bioelectric", label: "{slug} pelage emf" }}',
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
        "        { audio: tone_filtered, gain: 0.68, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.05 },",
        "        { audio: tone_high, gain: 0.3, offset_seconds: 0.04, fade_in_seconds: 0.0, fade_out_seconds: 0.04 }",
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
// Clips: {clips}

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
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.45 * time_s);
    let gait = clamp(speed_ms / 1.4, 0.0, 1.0);
    let ear = 0.5 + 0.5 * math.sin(two_pi * 0.2 * time_s);
    return {{
        morph_respiratory_ribcage: breath,
        morph_ear_perk: ear,
        clip_weight_rest: 1.0 - gait,
        clip_weight_active: gait,
        wind_ms: clamp(wind_ms, 0.0, 16.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 30.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        yield_or_observe: near_actor,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        nocturnal_blend: clamp(season_01, 0.0, 1.0)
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
let sample_tick = on_tick(0.2, 0.8, 1.0);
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

<{entity}> a eco:MammalSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon_n3 = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:MammalSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["plan"]}" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:tailLengthM "{model["tail_m"]}"^^xsd:decimal ;
    eco:spanM "{model["span_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "paw_y_0" ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_paw_plant> ;
    eco:hasSocket <{entity}#socket_snout_forage> ;
    eco:hasSocket <{entity}#socket_tail_or_patagium> ;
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
        "taxon.n3": taxon_n3,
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
        clips[clip] = {"duration_s": 1.4, "looping": True, "stride_m": round(max(0.02, model["body_m"] * 0.35), 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 30.0, "kind": "mammal_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:PawPlant", "id": "socket_paw_plant", "max_concurrent": 4},
        {"affordance_iri": "ecopunk:SnoutForage", "id": "socket_snout_forage", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:TailOrPatagium", "id": "socket_tail_or_patagium", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:GazeOrigin", "id": "socket_gaze", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-call.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.call"
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    if model["plan"] == "rakali":
        plenum["physics_matter"]["hydrostatics"] = {
            "buoyant": True,
            "specific_gravity": model["buoyancy"],
            "waterline_fraction_of_hull": 0.42,
            "displacement": "river_swimmer",
        }
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size is the adult midpoint in the public trait cache (head-body {model["body_m"]} m, tail {model["tail_m"]} m, span {model["span_m"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Basal paw contact on y = 0.0 m, +Y up, +Z forward. Pelvis, ribcage, cervical chain, skull, mandible, ears, limb segments, and caudal segments are separate lofted parts with at least three cross-section rings so the SKL2 rig can flex them.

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
    run_dir = RUNS / f"tw22-{slug}-{stamp}"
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
            "exhibit" if slug == "tachyglossus-aculeatus" else "production16",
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
    parser = argparse.ArgumentParser(description="Generate TW-22 Australian mammal repositories")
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
            f"== {model['slug']} parts={len(model['parts'])} joints={len(model['joints'])} "
            f"aabb={aabb_min}..{aabb_max} raised={model['raised']}",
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
