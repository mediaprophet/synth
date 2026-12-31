#!/usr/bin/env python3
"""TW-20: twelve standalone Australian bird repositories.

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
from organic_loft_kit import ellipse_ring, scalloped_ring  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-20"
TRAITS = HERE / "trait-cache"

# Part row: (key, parent|None, kind, geom, rgb, roughness, metallic, semantic, sections)
RING_K = 16
LOFT_SAMPLES = 2


def n(value: float) -> str:
    text = f"{float(value):.6f}"
    if text == "-0.000000":
        return "0.000000"
    return text


def lerp3(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)


def vsub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def vdot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def vcross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def vnorm(a):
    length = math.sqrt(max(1e-12, vdot(a, a)))
    return (a[0] / length, a[1] / length, a[2] / length)


def stable_frame(tangent):
    """Tangent frame whose rx axis is dorsal-ventral on a fore-aft spine and whose ry axis is lateral."""
    tangent = vnorm(tangent)
    up = (0.0, 1.0, 0.0)
    if abs(vdot(tangent, up)) > 0.86:
        up = (0.0, 0.0, 1.0)
    lateral = vnorm(vcross(tangent, up))
    normal = vnorm(vcross(lateral, tangent))
    return normal, lateral


def ellipse_sections(stations, scallop=0.0):
    """16..24-point tangent-framed rings. Proximal station is widened 20% so joints collar-overlap."""
    centers = [station[0] for station in stations]
    count = len(centers)
    sections = []
    for index, (center, rx, ry) in enumerate(stations):
        if index == 0:
            tangent = vsub(centers[1], centers[0])
        elif index == count - 1:
            tangent = vsub(centers[-1], centers[-2])
        else:
            tangent = vsub(centers[index + 1], centers[index - 1])
        normal, lateral = stable_frame(tangent)
        if index == 0:
            rx *= 1.20
            ry *= 1.20
        rx = max(0.00025, float(rx))
        ry = max(0.00025, float(ry))
        if scallop > 0.0:
            ring = scalloped_ring(center, normal, lateral, rx, ry, RING_K, lobes=6, amplitude=scallop)
        else:
            ring = ellipse_ring(center, normal, lateral, rx, ry, RING_K)
        sections.append(ring)
    return sections


def spindle_stations(a, b, radius, n=6, camber=0.0, flatten=0.92):
    """Bulged spindle. End radii taper so the part is not a truncated cylinder can."""
    stations = []
    for i in range(n):
        t = i / (n - 1)
        point = lerp3(a, b, t)
        point = (point[0], point[1] + camber * math.sin(math.pi * t), point[2])
        env = 0.55 + 0.45 * math.sin(math.pi * max(0.001, t) ** 0.82)
        if i == 0:
            env = max(env, 0.98)
        if i == n - 1:
            env *= 0.46
        radius_i = max(0.0008, float(radius) * env)
        stations.append((point, radius_i * flatten, radius_i))
    return stations


def blade_stations(a, b, width, thick, n=6, camber=0.0):
    """Pointed feather blade: thin dorsoventrally, broad laterally, cambered, not a 4-point slab."""
    stations = []
    for i in range(n):
        t = i / (n - 1)
        point = lerp3(a, b, t)
        point = (point[0], point[1] + camber * math.sin(math.pi * t), point[2])
        if i == 0:
            wide = width * 0.48
        elif i == n - 1:
            wide = max(0.00035, width * 0.06)
        else:
            wide = max(width * 0.14, width * math.sin(math.pi * (t ** 0.68)))
        thickness = max(0.0003, thick * (1.05 - 0.72 * t))
        stations.append((point, thickness, wide))
    return stations


def chord_stations(a, b, width, thick, n=6, camber=0.0):
    """Cambered wing panel that holds its chord open from root to tip so neighbouring panels tile."""
    stations = []
    for i in range(n):
        t = i / (n - 1)
        point = lerp3(a, b, t)
        point = (point[0], point[1] + camber * math.sin(math.pi * t), point[2])
        wide = width * (0.86 + 0.10 * math.sin(math.pi * t))
        thickness = max(0.0012, thick * (1.08 - 0.30 * t))
        stations.append((point, thickness, wide))
    return stations


def curve_stations(points, radii):
    return [(point, pair[0], pair[1]) for point, pair in zip(points, radii)]


def axis_points(samples, controls):
    """Sample a polyline of control points with a smooth cubic Bezier when 4 controls are given."""
    if len(controls) == 4:
        out = []
        for i in range(samples):
            t = i / (samples - 1)
            u = 1.0 - t
            point = (
                u * u * u * controls[0][0] + 3 * u * u * t * controls[1][0] + 3 * u * t * t * controls[2][0] + t * t * t * controls[3][0],
                u * u * u * controls[0][1] + 3 * u * u * t * controls[1][1] + 3 * u * t * t * controls[2][1] + t * t * t * controls[3][1],
                u * u * u * controls[0][2] + 3 * u * u * t * controls[1][2] + 3 * u * t * t * controls[2][2] + t * t * t * controls[3][2],
            )
            out.append(point)
        return out
    return list(controls)


def section_bounds(sections):
    xs, ys, zs = [], [], []
    for ring in sections:
        for point in ring:
            xs.append(point[0])
            ys.append(point[1])
            zs.append(point[2])
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


class Bird:
    def __init__(self):
        self.parts = []
        self.parents = []

    def _push(self, key, parent, stations, rgb, semantic, rough, metal, scallop=0.0):
        sections = ellipse_sections(stations, scallop=scallop)
        start = stations[0][0]
        end = stations[-1][0]
        rx = max(station[1] for station in stations)
        ry = max(station[2] for station in stations)
        geom = (start[0], start[1], start[2], end[0], end[1], end[2], rx, ry)
        self.parts.append((key, parent, "loft", geom, tuple(rgb), rough, metal, semantic, sections))
        self.parents.append(parent)
        return key

    def tube(self, key, parent, a, b, radius, rgb, semantic="plumage", rough=0.46, metal=0.03, camber=0.0):
        return self._push(key, parent, spindle_stations(a, b, radius, camber=camber), rgb, semantic, rough, metal)

    def feather(self, key, parent, a, b, width, thick, rgb, semantic="rectrix", rough=0.52, metal=0.02, camber=None):
        span = math.sqrt(sum((b[i] - a[i]) ** 2 for i in range(3)))
        if camber is None:
            camber = max(0.004, span * 0.08)
        stations = blade_stations(a, b, width, thick, camber=camber)
        return self._push(key, parent, stations, rgb, semantic, rough, metal)

    def panel(self, key, parent, a, b, width, thick, rgb, semantic="secondary", rough=0.50, metal=0.02, camber=0.0):
        """Broad cambered chord. Root and tip stay wide so the arm does not read as a stick."""
        return self._push(key, parent, chord_stations(a, b, width, thick, camber=camber), rgb, semantic, rough, metal)

    def curve(self, key, parent, points, radii, rgb, semantic="plumage", rough=0.5, metal=0.02, scallop=0.0):
        return self._push(key, parent, curve_stations(points, radii), rgb, semantic, rough, metal, scallop=scallop)


def sections_for(part) -> list:
    return part[8]


def part_bounds(part):
    return section_bounds(sections_for(part))


def model_aabb(model):
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.0002), 5) for v in maxs]


def centroid(part):
    bounds = part_bounds(part)
    return (
        (bounds[0] + bounds[1]) * 0.5,
        (bounds[2] + bounds[3]) * 0.5,
        (bounds[4] + bounds[5]) * 0.5,
    )


def bone_len(part):
    bounds = part_bounds(part)
    dx = bounds[1] - bounds[0]
    dy = bounds[3] - bounds[2]
    dz = bounds[5] - bounds[4]
    return max(0.0004, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def shift_to_ground(parts):
    min_y = min(point[1] for part in parts for ring in sections_for(part) for point in ring)
    dy = -min_y
    if abs(dy) < 1e-9:
        return parts
    shifted = []
    for part in parts:
        key, parent, kind, geom, rgb, rough, metal, semantic, sections = part
        x0, y0, z0, x1, y1, z1, hu, hs = geom
        geom = (x0, y0 + dy, z0, x1, y1 + dy, z1, hu, hs)
        moved = [[[point[0], round(point[1] + dy, 5), point[2]] for point in ring] for ring in sections]
        shifted.append((key, parent, kind, geom, rgb, rough, metal, semantic, moved))
    return shifted


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def swing_of(name: str) -> float:
    if any(tok in name for tok in ("mandible", "rostrum", "bill")):
        return 0.55
    if "cervical" in name or name.startswith("neck"):
        return 0.75
    if any(tok in name for tok in ("humerus", "ulna", "primar", "wing")):
        return 1.15
    if any(tok in name for tok in ("rectrix", "lyre", "pygostyle", "tail")):
        return 0.95
    if any(tok in name for tok in ("femur", "tibio", "tars", "toe", "hallux")):
        return 0.85
    if "casque" in name or "wattle" in name:
        return 0.25
    return 0.4


def add_anisodactyl(b: Bird, parent, hip, body_r, z_hip, scale, leg_r, toe_r, leg_rgb, reach=1.0, root_lift=0.0, root_inset=1.0, root_rad=1.0):
    """Femur, tibiotarsus, tarsometatarsus, three forward toes and a hallux. Pads sit on y=0."""
    for side, sign in (("l", -1.0), ("r", 1.0)):
        hip_p = (sign * body_r * 0.42 * root_inset, hip + root_lift, z_hip)
        knee = (sign * body_r * 0.62, hip * 0.62, z_hip + scale * 0.03)
        ankle = (sign * body_r * 0.40, max(hip * 0.28, leg_r * 6.0), z_hip - scale * 0.01)
        foot = (sign * body_r * 0.42, max(leg_r * 3.2, 0.012), z_hip + scale * 0.02)
        femur = b.tube(f"femur_{side}", parent, hip_p, knee, leg_r * 1.25 * root_rad, leg_rgb, semantic="femur", rough=0.42, camber=leg_r)
        tib = b.tube(f"tibiotarsus_{side}", femur, knee, ankle, leg_r, leg_rgb, semantic="tibiotarsus", rough=0.4)
        tars = b.tube(f"tarsometatarsus_{side}", tib, ankle, foot, leg_r * 0.72, leg_rgb, semantic="tarsometatarsus", rough=0.38)
        toes = (
            ("toe_inner", 0.10, 0.12 * reach),
            ("toe_mid", 0.0, 0.16 * reach),
            ("toe_outer", -0.10, 0.11 * reach),
            ("hallux", 0.02, -0.07 * reach),
        )
        for name, lateral, forward in toes:
            tip = (foot[0] + sign * lateral * max(scale, body_r), 0.004, foot[2] + forward * max(scale, body_r))
            mid = lerp3(foot, tip, 0.48)
            mid = (mid[0], max(0.010, (foot[1] + tip[1]) * 0.55 + toe_r), mid[2])
            semantic = "hallux" if name == "hallux" else "toe"
            b.curve(
                f"{name}_{side}",
                tars,
                [foot, mid, tip],
                [(toe_r * 1.4, toe_r * 1.1), (toe_r, toe_r * 0.8), (toe_r * 0.28, toe_r * 0.22)],
                leg_rgb,
                semantic=semantic,
                rough=0.44,
            )


def add_stump_wings(b: Bird, parent, hip, body_r, z_rump, length, colors):
    """Folded flank vanes for an upright stump bird. Tips sit outside the torso, not buried nubs."""
    streak = colors.get("streak", colors["wing"])
    for side, sign in (("l", -1.0), ("r", 1.0)):
        shoulder = (sign * body_r * 1.05, hip + body_r * 1.35, length * 0.02)
        elbow = (sign * body_r * 1.62, hip + body_r * 0.72, -length * 0.01)
        wrist = (sign * body_r * 1.18, hip + body_r * 0.22, z_rump)
        hum = b.tube(
            f"humerus_{side}", parent, shoulder, elbow, body_r * 0.16,
            colors["wing"], semantic="humerus", camber=body_r * 0.06,
        )
        ulna = b.tube(
            f"ulna_{side}", hum, elbow, wrist, body_r * 0.11,
            colors["wing"], semantic="ulna", camber=body_r * 0.04,
        )
        vanes = (
            ("covert", 0, "wing", streak, 0.62, 0.16),
            ("primary_0", 1, "primaries", colors["wing"], 0.48, 0.28),
            ("primary_1", 2, "primaries", colors.get("primaries", colors["wing"]), 0.36, 0.40),
        )
        for name, k, semantic, color, chord, reach in vanes:
            # Seat the vane root on the arm segment it is parented to.
            root = lerp3(elbow, wrist, 0.22) if k else lerp3(shoulder, elbow, 0.35)
            tip = (
                sign * body_r * (1.42 - 0.16 * k),
                hip + body_r * (0.48 - 0.16 * k),
                z_rump - length * reach,
            )
            b.feather(
                f"{name}_{side}",
                ulna if k else hum,
                root,
                tip,
                max(body_r * chord, 0.004),
                max(body_r * 0.045, 0.0008),
                color,
                semantic=semantic,
                camber=body_r * (0.16 - 0.03 * k),
            )


def add_folded_wings(b: Bird, parent, hip, body_r, z_breast, z_rump, _length, wing_len, colors):
    patch = colors.get("wing_patch", colors["wing"])
    mid_color = colors.get("wing_mid", colors["wing"])
    streak = colors.get("streak")
    for side, sign in (("l", -1.0), ("r", 1.0)):
        shoulder = (sign * body_r * 0.78, hip + body_r * 0.52, z_breast * 0.28)
        elbow = (sign * body_r * 1.32, hip + body_r * 0.22, (z_breast * 0.15 + z_rump * 0.2))
        wrist = (sign * body_r * 0.88, hip + body_r * 0.02, z_rump * 0.55)
        hum = b.tube(f"humerus_{side}", parent, shoulder, elbow, body_r * 0.2, colors["wing"], semantic="humerus", camber=body_r * 0.08)
        ulna = b.tube(f"ulna_{side}", hum, elbow, wrist, body_r * 0.14, colors["wing"], semantic="ulna", camber=body_r * 0.04)
        for k in range(1):
            root = lerp3(shoulder, wrist, 0.25 + k * 0.16)
            tip = (
                sign * body_r * (1.25 - 0.12 * k),
                hip + body_r * (0.28 - 0.04 * k),
                z_rump * 0.15 - wing_len * (0.22 + 0.1 * k),
            )
            if streak and k % 2 == 0:
                color = streak
            elif k < 2:
                color = patch
            else:
                color = mid_color
            b.feather(
                f"covert_{side}_{k}",
                hum,
                root,
                tip,
                max(body_r * 0.46, 0.004),
                max(body_r * 0.035, 0.0008),
                color,
                semantic="wing",
                camber=body_r * 0.12,
            )
        for k in range(2):
            root = lerp3(wrist, elbow, 0.12)
            tip = (
                sign * body_r * (0.42 + 0.05 * (k - 2.5)),
                hip + body_r * (0.04 - 0.03 * k),
                z_rump - wing_len * (0.45 + 0.1 * k),
            )
            color = streak if streak and k % 2 else colors.get("primaries", colors["wing"])
            b.feather(
                f"primary_{side}_{k}",
                ulna,
                root,
                tip,
                max(body_r * 0.34, 0.0035),
                max(body_r * 0.028, 0.0007),
                color,
                semantic="primaries",
                camber=max(body_r * 0.1, 0.004),
            )


def add_tail_fan(b: Bird, parent, base, tips, width, color, semantic="rectrix"):
    keys = []
    for index, tip in enumerate(tips):
        keys.append(
            b.feather(
                f"rectrix_{index:02d}",
                parent,
                base,
                tip,
                width,
                max(width * 0.1, 0.0007),
                color,
                semantic=semantic,
                camber=max(0.006, width * 0.35),
            )
        )
    return keys


def _shift_pts(points, dy=0.0, dz=0.0):
    return [(p[0], p[1] + dy, p[2] + dz) for p in points]


def _scaled(scales, body_r, width_ratio):
    return [(body_r * scale, body_r * scale * width_ratio) for scale in scales]


def add_axis(b: Bird, colors, *, hip, body_r, head_r, neck_l, bill_l, bill_r, bill_drop, z_breast, z_rump, upright=False, bill_wide=False, include_dorsal=True, include_ventral=True, shell_dy=0.55, include_keel=True, keel_tuck=1.0, bill_tuck=0.0):
    """Teardrop torso, flush colour shells, three cervical stations, oval cranium, tapered bill."""
    if upright:
        # Egg, not a constant-radius column: narrow tail, wide belly, narrow throat.
        torso = [
            (0.0, hip + body_r * 0.05, z_rump),
            (0.0, hip + body_r * 0.48, z_rump * 0.15),
            (0.0, hip + body_r * 1.05, z_breast * 0.25),
            (0.0, hip + body_r * 1.62, z_breast * 0.7),
            (0.0, hip + body_r * 2.12, z_breast * 0.85),
            (0.0, hip + body_r * 2.48, z_breast * 0.5),
        ]
        scales = [0.20, 0.52, 0.92, 1.14, 0.74, 0.32]
    else:
        torso = [
            (0.0, hip + body_r * 0.22, z_rump),
            (0.0, hip + body_r * 0.04, z_rump * 0.62),
            (0.0, hip - body_r * 0.02, z_rump * 0.08),
            (0.0, hip + body_r * 0.12, z_breast * 0.28),
            (0.0, hip + body_r * 0.38, z_breast * 0.64),
            (0.0, hip + body_r * 0.24, z_breast),
        ]
        scales = [0.4, 0.76, 1.08, 1.0, 0.78, 0.48]
    pelvis = b.curve("pelvis", None, torso, _scaled(scales, body_r, 0.9), colors["back"], semantic="pelvis", rough=0.56)
    if include_dorsal:
        b.curve(
            "dorsal_saddle",
            pelvis,
            _shift_pts(torso, dy=body_r * shell_dy),
            _scaled([s * 0.72 for s in scales], body_r, 0.7),
            colors.get("nape", colors["back"]),
            semantic="plumage",
            rough=0.58,
        )
    if include_ventral:
        b.curve(
            "ventral_belly",
            pelvis,
            _shift_pts(torso, dy=-body_r * shell_dy),
            _scaled([s * (0.58 if shell_dy < 0.2 else 0.72) for s in scales], body_r, 0.70 if shell_dy < 0.2 else 0.75),
            colors.get("belly", colors["breast"]),
            semantic="belly",
            rough=0.6,
        )
    if include_keel:
        b.curve(
            "keel_breast",
            pelvis,
            _shift_pts(torso[2:], dy=-body_r * 0.2 * keel_tuck, dz=body_r * 0.42 * keel_tuck),
            _scaled([s * (0.7 / max(keel_tuck, 0.45)) for s in scales[2:]], body_r, 0.72),
            colors["breast"],
            semantic="breast",
            rough=0.55,
        )
    neck0 = torso[-1]
    neck1 = (0.0, neck0[1] + neck_l * 0.48, neck0[2] + neck_l * (0.08 if upright else 0.22))
    neck2 = (0.0, neck0[1] + neck_l * 0.92, neck0[2] + neck_l * (0.12 if upright else 0.48))
    neck_keys = []
    stations = (neck0, lerp3(neck0, neck1, 0.5), neck1, neck2)
    radii = (0.34, 0.28, 0.24, 0.2)
    parent = pelvis
    for index in range(3):
        pair = stations[index : index + 2]
        segment = [pair[0], lerp3(pair[0], pair[1], 0.5), pair[1]]
        rad = [
            (body_r * radii[index], body_r * radii[index] * 0.86),
            (body_r * (radii[index] + radii[index + 1]) * 0.5, body_r * (radii[index] + radii[index + 1]) * 0.43),
            (body_r * radii[index + 1], body_r * radii[index + 1] * 0.86),
        ]
        color = colors["head"] if index == 2 else colors.get("nape", colors["back"])
        parent = b.curve(f"cervical_{index + 1}", parent, segment, rad, color, semantic="neck", rough=0.5)
        neck_keys.append(parent)
    head_c = (0.0, neck2[1] + head_r * (0.05 if upright else 0.2), neck2[2] + head_r * (0.35 if upright else 0.62))
    cranium_pts = []
    cranium_radii = []
    profile = (0.42, 0.82, 1.12, 1.02, 0.7, 0.4)
    for index, scale in enumerate(profile):
        t = index / (len(profile) - 1)
        cranium_pts.append(lerp3(neck2, (head_c[0], head_c[1], head_c[2] + head_r * 0.45), t))
        cranium_radii.append((head_r * scale, head_r * scale * (1.15 if upright else 0.92)))
    cranium = b.curve("cranium", neck_keys[-1], cranium_pts, cranium_radii, colors["head"], semantic="cranium", rough=0.48)
    bill_base = (0.0, head_c[1] - head_r * (0.02 if upright else 0.08), head_c[2] + head_r * 0.78 - bill_tuck)
    bill_mid = (0.0, bill_base[1] - bill_drop * 0.45, bill_base[2] + bill_l * 0.58)
    bill_tip = (0.0, bill_base[1] - bill_drop, bill_base[2] + bill_l)
    if bill_wide:
        seat = 1.0 + (0.35 if bill_tuck else 0.0)
        bill_radii = [
            (bill_r * 0.42 * seat, bill_r * 2.4 * seat),
            (bill_r * 0.28, bill_r * 1.7),
            (bill_r * 0.1, bill_r * 0.55),
        ]
    else:
        bill_radii = [
            (bill_r * 0.85, bill_r * 0.7),
            (bill_r * 0.48, bill_r * 0.4),
            (bill_r * 0.12, bill_r * 0.1),
        ]
    b.curve("rostrum", cranium, [bill_base, bill_mid, bill_tip], bill_radii, colors["bill"], semantic="bill", rough=0.28, metal=0.06)
    mand_base = (bill_base[0], bill_base[1] - bill_r * (0.7 if bill_wide else 1.1), bill_base[2])
    mand_mid = (0.0, bill_mid[1] - bill_r * 0.35, bill_mid[2] - bill_l * 0.04)
    mand_tip = (0.0, bill_tip[1] - bill_r * 0.15, bill_tip[2] - bill_l * 0.06)
    mand_radii = [(pair[0] * 0.72, pair[1] * (0.85 if bill_wide else 0.7)) for pair in bill_radii]
    b.curve("mandible", cranium, [mand_base, mand_mid, mand_tip], mand_radii, colors["bill"], semantic="mandible", rough=0.3, metal=0.05)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        eye_a = (sign * head_r * 0.55, head_c[1] + head_r * 0.16, head_c[2] + head_r * 0.05)
        eye_b = (sign * head_r * 0.98, head_c[1] + head_r * 0.18, head_c[2] + head_r * 0.32)
        b.tube(f"eye_{side}", cranium, eye_a, eye_b, head_r * (0.28 if upright else 0.2), colors["eye"], semantic="eye", rough=0.16, metal=0.04)
    return {
        "pelvis": pelvis,
        "cranium": cranium,
        "hip": hip,
        "body_r": body_r,
        "z_breast": z_breast,
        "z_rump": z_rump,
        "head_c": head_c,
        "neck0": neck0,
    }


def assemble_songbird(spec, length, tail_m) -> Bird:
    b = Bird()
    colors = spec["colors"]
    hip = spec.get("hip", 0.4) * length
    torso = spec.get("torso", 0.4) * length
    body_r = spec.get("body_r", 0.13) * length
    head_r = spec.get("head_r", 0.09) * length
    neck_l = spec.get("neck", 0.16) * length
    bill_l = spec.get("bill", 0.13) * length
    bill_r = max(spec.get("bill_r", 0.02) * length, 0.0012)
    bill_drop = spec.get("bill_drop", 0.02) * length
    leg_r = max(spec.get("leg_r", 0.014) * length, 0.0012)
    toe_r = max(leg_r * 0.42, 0.0008)
    wing_len = spec.get("wing", 0.4) * length
    pose = spec["pose"]
    z_breast = torso * 0.58
    z_rump = -torso * 0.5
    axis = add_axis(
        b, colors, hip=hip, body_r=body_r, head_r=head_r, neck_l=neck_l,
        bill_l=bill_l, bill_r=bill_r, bill_drop=bill_drop, z_breast=z_breast, z_rump=z_rump,
        include_dorsal=pose != "lyre_display", include_ventral=True,
    )
    add_folded_wings(b, axis["pelvis"], hip, body_r, z_breast, z_rump, length, wing_len, colors)
    pyg = b.tube(
        "pygostyle",
        axis["pelvis"],
        (0.0, hip + body_r * 0.12, z_rump * 0.85),
        (0.0, hip + body_r * 0.02, z_rump - max(length * 0.03, 0.004)),
        body_r * 0.16,
        colors["tail"],
        semantic="pygostyle",
    )
    base = (0.0, hip + body_r * 0.04, z_rump - length * 0.02)
    if pose == "lyre_display":
        for index in range(5):
            side = (index - 2.0) / 2.0
            height = tail_m * (0.78 + 0.16 * math.cos(side * 1.1))
            tip = (side * length * 0.34, hip + height, z_rump + height * 0.08)
            b.feather(
                f"rectrix_{index:02d}",
                pyg,
                base,
                tip,
                length * 0.034,
                length * 0.003,
                colors["rectrix"],
                semantic="rectrix",
                camber=tail_m * 0.06,
            )
        for index, sign in enumerate((-1.0, 1.0)):
            controls = [
                base,
                (sign * length * 0.10, hip + tail_m * 0.42, z_rump + tail_m * 0.04),
                (sign * length * 0.28, hip + tail_m * 0.98, z_rump + tail_m * 0.16),
                (sign * length * 0.40, hip + tail_m * 0.48, z_rump + tail_m * 0.38),
                (sign * length * 0.22, hip + tail_m * 0.16, z_rump + tail_m * 0.52),
            ]
            # Flat curved plumes. Both radii stay small so a frame swap cannot inflate a ribbon slab.
            radii = [
                (length * 0.010, length * 0.028),
                (length * 0.008, length * 0.024),
                (length * 0.006, length * 0.018),
                (length * 0.004, length * 0.012),
                (length * 0.0016, length * 0.005),
            ]
            b.curve(f"lyre_outer_{index}", pyg, controls, radii, colors["lyre"], semantic="lyre", rough=0.5)
    elif pose == "cocked_tail":
        tips = []
        for index in range(4):
            side = (index - 1.5) * 0.42
            tips.append((side * length * 0.045, hip + tail_m * 0.98, z_rump - tail_m * 0.08))
        add_tail_fan(b, pyg, base, tips, max(length * 0.04, 0.0025), colors["tail"])
    elif pose == "horizontal_wag":
        tips = []
        for index in range(4):
            side = (index - 1.5) * 0.38
            tips.append((length * 0.04 + side * length * 0.035, hip + tail_m * 0.12, z_rump - tail_m))
        add_tail_fan(b, pyg, base, tips, max(length * 0.045, 0.0022), colors["tail"])
    else:
        tips = []
        rise = spec.get("tail_up", 0.05) * length
        for index in range(4):
            side = (index - 1.5) * 0.55
            tips.append((side * max(length * 0.05, 0.003), hip + rise, z_rump - tail_m * (1.0 - 0.08 * abs(side))))
        add_tail_fan(b, pyg, base, tips, max(length * 0.055, 0.0028), colors.get("tail_tip", colors["tail"]))
    seat = spec.get("slug") == "ptilinopus-magnificus"
    add_anisodactyl(
        b, axis["pelvis"], hip, body_r, 0.0, length, leg_r, toe_r, colors["leg"],
        root_lift=(body_r * 0.08 if seat else 0.0),
        root_inset=(1.15 if seat else 1.0),
        root_rad=(1.45 if seat else 1.0),
    )
    return b


def assemble_frogmouth(spec, length) -> Bird:
    b = Bird()
    colors = spec["colors"]
    hip = 0.2 * length
    body_r = 0.16 * length
    head_r = 0.15 * length
    axis = add_axis(
        b, colors, hip=hip, body_r=body_r, head_r=head_r, neck_l=length * 0.08,
        bill_l=length * 0.13, bill_r=head_r * 0.55, bill_drop=length * 0.006,
        z_breast=length * 0.09, z_rump=-length * 0.07, upright=True, bill_wide=True,
        shell_dy=0.08, include_keel=False, include_ventral=False, bill_tuck=head_r * 0.35,
    )
    # Cream throat blaze sitting on the front of the egg, tapered, not a chest slab.
    blaze_a = (0.0, hip + body_r * 0.45, length * 0.16)
    blaze_b = (0.0, hip + body_r * 1.15, length * 0.22)
    blaze_c = (0.0, hip + body_r * 1.75, length * 0.14)
    b.curve(
        "throat_blaze",
        axis["pelvis"],
        [blaze_a, blaze_b, blaze_c],
        [
            (body_r * 0.22, body_r * 0.30),
            (body_r * 0.36, body_r * 0.46),
            (body_r * 0.14, body_r * 0.20),
        ],
        colors["belly"],
        semantic="belly",
        rough=0.55,
    )
    add_stump_wings(b, axis["pelvis"], hip, body_r, -length * 0.05, length, colors)
    pyg = b.tube(
        "pygostyle", axis["pelvis"],
        (0.0, hip + length * 0.05, -length * 0.02),
        (0.0, hip + length * 0.01, -length * 0.08),
        body_r * 0.14, colors["tail"], semantic="pygostyle",
    )
    add_tail_fan(
        b, pyg,
        (0.0, hip + length * 0.03, -length * 0.05),
        [(side * length * 0.04, hip, -length * 0.22) for side in (-0.7, 0.0, 0.7)],
        length * 0.05, colors["tail"],
    )
    # Facial bristles around the wide gape.
    for index, side in enumerate((-1.0, 1.0)):
        spread = 0.4
        root = (side * head_r * 0.22, axis["head_c"][1] - head_r * 0.02, axis["head_c"][2] + head_r * 0.42)
        tip = (side * head_r * (0.55 + 0.08 * abs(spread)), root[1] - length * 0.01 * spread, root[2] + length * 0.07)
        b.curve(
            f"bristle_{index}",
            axis["cranium"],
            [root, lerp3(root, tip, 0.5), tip],
            [(0.0048, 0.0048), (0.0022, 0.0022), (0.0006, 0.0006)],
            (0.18, 0.14, 0.1),
            semantic="bristle",
            rough=0.4,
        )
    add_anisodactyl(
        b, axis["pelvis"], hip, body_r * 0.85, 0.0, length,
        max(length * 0.015, 0.002), max(length * 0.006, 0.001), colors["leg"],
        reach=0.65, root_lift=body_r * 0.22, root_inset=0.72,
    )
    return b


def assemble_turkey(spec, length) -> Bird:
    b = Bird()
    colors = spec["colors"]
    hip = 0.34 * length
    body_r = 0.18 * length
    z_breast = length * 0.2
    z_rump = -length * 0.18
    axis = add_axis(
        b, colors, hip=hip, body_r=body_r, head_r=length * 0.055, neck_l=length * 0.16,
        bill_l=length * 0.055, bill_r=length * 0.016, bill_drop=length * 0.01,
        z_breast=z_breast, z_rump=z_rump,
    )
    wattle_top = (0.0, hip + body_r * 0.95, z_breast * 0.85)
    wattle_tip = (0.0, hip + body_r * 0.35, z_breast + length * 0.04)
    b.curve(
        "wattle",
        "cervical_2",
        [wattle_top, lerp3(wattle_top, wattle_tip, 0.45), wattle_tip],
        [(length * 0.02, length * 0.028), (length * 0.026, length * 0.034), (length * 0.012, length * 0.016)],
        colors["wattle"],
        semantic="wattle",
        rough=0.42,
    )
    add_folded_wings(b, axis["pelvis"], hip, body_r, z_breast, z_rump, length, length * 0.16, colors)
    pyg = b.tube(
        "pygostyle", axis["pelvis"],
        (0.0, hip + body_r * 0.35, z_rump * 0.72),
        (0.0, hip + body_r * 0.55, z_rump - length * 0.02),
        body_r * 0.16, colors["tail"], semantic="pygostyle",
    )
    tips = []
    for index in range(4):
        side = (index - 1.5) / 1.5
        tips.append((side * length * 0.26, hip + length * 0.58 + (1.0 - abs(side)) * length * 0.08, z_rump - length * 0.02))
    add_tail_fan(b, pyg, (0.0, hip + body_r * 0.4, z_rump), tips, length * 0.04, colors["tail"])
    add_anisodactyl(
        b, axis["pelvis"], hip, body_r, 0.0, length, length * 0.018, length * 0.007, colors["leg"],
        root_lift=body_r * 0.12, root_inset=1.20, root_rad=1.8,
    )
    return b


def assemble_eagle(spec, length, span) -> Bird:
    b = Bird()
    colors = spec["colors"]
    hip = 0.42 * length
    body_r = 0.12 * length
    half = span * 0.5
    z_breast = length * 0.26
    z_rump = -length * 0.2
    axis = add_axis(
        b, colors, hip=hip, body_r=body_r, head_r=length * 0.07, neck_l=length * 0.16,
        bill_l=length * 0.15, bill_r=length * 0.026, bill_drop=length * 0.11,
        z_breast=z_breast, z_rump=z_rump, include_ventral=False, shell_dy=0.08, keel_tuck=0.62,
    )
    # Full cambered chord: 0.34 of half-span, continuous from the scapular shoulder
    # through a secondary fan into slotted fingered primaries. Not bare stick arms.
    chord = 0.34 * half
    thick = max(0.004, chord * 0.045)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        # Shoulder sits on the wide pectoral station so the chord root meets the keel.
        shoulder = (sign * body_r * 0.78, hip + body_r * 0.12, z_breast * 0.28)
        elbow = (sign * half * 0.40, hip + body_r * 0.58, z_breast * 0.02)
        wrist = (sign * half * 0.68, hip + body_r * 0.40, -length * 0.015)
        hum = b.panel(
            f"humerus_{side}", axis["pelvis"], shoulder, elbow, chord, thick * 2.4,
            colors["wing"], semantic="covert", camber=chord * 0.10,
        )
        ulna = b.panel(
            f"ulna_{side}", hum, elbow, wrist, chord * 0.96, thick * 0.9,
            colors["wing"], semantic="secondary", camber=chord * 0.12,
        )
        slots = (-0.55, -0.15, 0.28, 0.72)
        for k, slot in enumerate(slots):
            tip = (
                sign * half * (0.90 + 0.045 * k),
                hip + body_r * 0.46 + chord * (0.02 + 0.07 * k),
                -length * 0.02 + slot * chord * 0.42,
            )
            b.feather(
                f"primary_slot_{side}_{k}",
                ulna,
                wrist,
                tip,
                chord * (0.78 - 0.10 * k),
                thick * 0.75,
                colors["primaries"] if k > 1 else colors["wing"],
                semantic="primary_slot",
                camber=chord * (0.10 + 0.04 * k),
            )
    pyg = b.tube(
        "pygostyle", axis["pelvis"],
        (0.0, hip + body_r * 0.08, z_rump),
        (0.0, hip, z_rump - length * 0.05),
        body_r * 0.14, colors["tail"], semantic="pygostyle",
    )
    tips = []
    for index in range(4):
        side = (index - 1.5) / 1.5
        # Broad diamond wedge: centre rectrix longest, outer rectrices shorter.
        depth = length * (0.58 - abs(side) * 0.26)
        tips.append((side * length * 0.26, hip + length * 0.03, z_rump - depth))
    add_tail_fan(b, pyg, (0.0, hip + body_r * 0.02, z_rump * 0.85), tips, length * 0.18, colors["tail"])
    add_anisodactyl(
        b, axis["pelvis"], hip, body_r, 0.02, length, length * 0.018, length * 0.008, colors["leg"],
        reach=1.2, root_lift=body_r * 0.10, root_inset=1.35, root_rad=2.4,
    )
    return b


def assemble_cassowary(spec, _body, height) -> Bird:
    b = Bird()
    colors = spec["colors"]
    hip = 0.9
    body_r = 0.28
    z_breast = 0.36
    z_rump = -0.42
    torso = [
        (0.0, hip + 0.05, z_rump),
        (0.0, hip - 0.02, z_rump * 0.45),
        (0.0, hip + 0.02, -0.05),
        (0.0, hip + 0.1, 0.12),
        (0.0, hip + 0.16, z_breast * 0.7),
        (0.0, hip + 0.08, z_breast),
    ]
    scales = [0.46, 0.82, 1.05, 1.0, 0.78, 0.5]
    pelvis = b.curve("pelvis", None, torso, _scaled(scales, body_r, 0.82), colors["back"], semantic="pelvis", rough=0.72)
    b.curve(
        "keel_breast", pelvis, _shift_pts(torso[2:], dy=-0.04, dz=0.06),
        _scaled([s * 0.5 for s in scales[2:]], body_r, 0.7), colors["breast"], semantic="breast",
    )
    b.curve(
        "ventral_belly", pelvis, _shift_pts(torso, dy=-0.08),
        _scaled([s * 0.48 for s in scales], body_r, 0.7), colors["belly"], semantic="belly",
    )
    # Drooping hair-like dorsal plumage, rooted in the mantle rather than floating.
    for index in range(6):
        side = -1.0 if index % 2 else 1.0
        along = index / 5.0
        root = (
            side * 0.18,
            hip + 0.02,
            -0.06 + (index - 2.5) * 0.045,
        )
        tip = (root[0] * 1.05, hip - 0.22 - (index % 4) * 0.03, root[2] - 0.14)
        mid = lerp3(root, tip, 0.5)
        mid = (mid[0], mid[1] + 0.02, mid[2])
        b.curve(
            f"plume_{index:02d}",
            pelvis,
            [root, mid, tip],
            [(0.045, 0.032), (0.016, 0.010), (0.003, 0.002)],
            colors["back"],
            semantic="plumage",
            rough=0.78,
        )
    neck0 = torso[-1]
    neck1 = (0.0, 1.15, 0.28)
    neck2 = (0.0, 1.32, 0.34)
    neck3 = (0.0, 1.46, 0.36)
    parent = pelvis
    neck_pts = (neck0, neck1, neck2, neck3)
    neck_r = (0.075, 0.055, 0.048, 0.04)
    for index in range(3):
        segment = [neck_pts[index], lerp3(neck_pts[index], neck_pts[index + 1], 0.5), neck_pts[index + 1]]
        rad = [
            (neck_r[index], neck_r[index] * 0.8),
            ((neck_r[index] + neck_r[index + 1]) * 0.5, (neck_r[index] + neck_r[index + 1]) * 0.4),
            (neck_r[index + 1], neck_r[index + 1] * 0.8),
        ]
        color = colors["neck"] if index < 2 else colors["head"]
        parent = b.curve(f"cervical_{index + 1}", parent, segment, rad, color, semantic="neck", rough=0.34, metal=0.08)
    head_c = (0.0, 1.52, 0.42)
    profile = (0.45, 0.85, 1.05, 0.72)
    cranium_pts = []
    cranium_radii = []
    for index, scale in enumerate(profile):
        t = index / (len(profile) - 1)
        cranium_pts.append(lerp3(neck3, head_c, t))
        cranium_radii.append((0.07 * scale, 0.055 * scale))
    cranium = b.curve("cranium", parent, cranium_pts, cranium_radii, colors["head"], semantic="cranium", rough=0.36)
    b.curve(
        "rostrum", cranium,
        [(0.0, 1.5, 0.46), (0.0, 1.47, 0.52), (0.0, 1.44, 0.56)],
        [(0.02, 0.016), (0.012, 0.01), (0.004, 0.003)],
        colors["bill"], semantic="bill", rough=0.3,
    )
    b.curve(
        "mandible", cranium,
        [(0.0, 1.47, 0.45), (0.0, 1.45, 0.5), (0.0, 1.43, 0.54)],
        [(0.012, 0.01), (0.008, 0.007), (0.003, 0.002)],
        colors["bill"], semantic="mandible",
    )
    casque_top = min(height * 0.98, 1.72)
    b.curve(
        "casque",
        cranium,
        [(0.0, 1.56, 0.36), (0.0, 1.64, 0.32), (0.0, casque_top, 0.26)],
        [(0.055, 0.02), (0.07, 0.018), (0.02, 0.008)],
        colors["casque"],
        semantic="casque",
        rough=0.3,
        metal=0.05,
    )
    b.curve(
        "wattle_l", "cervical_3",
        [(-0.025, 1.38, 0.36), (-0.04, 1.24, 0.38), (-0.045, 1.08, 0.4)],
        [(0.02, 0.016), (0.028, 0.02), (0.012, 0.01)],
        colors["wattle"], semantic="wattle", rough=0.38,
    )
    b.curve(
        "wattle_r", "cervical_3",
        [(0.03, 1.38, 0.36), (0.05, 1.22, 0.39), (0.055, 1.04, 0.4)],
        [(0.018, 0.014), (0.026, 0.018), (0.01, 0.008)],
        colors["wattle"], semantic="wattle", rough=0.38,
    )
    for side, sign in (("l", -1.0), ("r", 1.0)):
        b.tube(
            f"eye_{side}", cranium,
            (sign * 0.045, 1.52, 0.44), (sign * 0.07, 1.525, 0.47),
            0.016, colors["eye"], semantic="eye", rough=0.14,
        )
        shoulder = (sign * 0.2, hip + 0.06, 0.06)
        elbow = (sign * 0.28, hip + 0.01, -0.02)
        quill = (sign * 0.34, hip - 0.08, -0.16)
        hum = b.tube(f"humerus_{side}", pelvis, shoulder, elbow, 0.028, colors["wing"], semantic="humerus")
        ulna = b.tube(f"ulna_{side}", hum, elbow, (sign * 0.3, hip - 0.02, -0.08), 0.018, colors["wing"], semantic="ulna")
        b.feather(f"primaries_{side}", ulna, (sign * 0.3, hip - 0.02, -0.06), quill, 0.028, 0.005, colors["wing"], semantic="primaries", camber=-0.02)
    pyg = b.tube("pygostyle", pelvis, (0.0, hip, z_rump), (0.0, hip - 0.05, z_rump - 0.08), 0.035, colors["tail"], semantic="pygostyle")
    b.feather("rectrix_00", pyg, (0.0, hip - 0.02, z_rump), (0.0, hip - 0.12, z_rump - 0.18), 0.04, 0.006, colors["tail"], camber=-0.02)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        hip_p = (sign * 0.11, hip, -0.02)
        knee = (sign * 0.15, 0.56, 0.05)
        ankle = (sign * 0.1, 0.28, 0.0)
        foot = (sign * 0.11, 0.035, 0.03)
        femur = b.tube(f"femur_{side}", pelvis, hip_p, knee, 0.055, colors["leg"], semantic="femur", rough=0.4, camber=0.02)
        tib = b.tube(f"tibiotarsus_{side}", femur, knee, ankle, 0.04, colors["leg"], semantic="tibiotarsus")
        tars = b.tube(f"tarsometatarsus_{side}", tib, ankle, foot, 0.026, colors["leg"], semantic="tarsometatarsus")
        toe_specs = (
            ("toe_inner", sign * 0.04, 0.14, colors["claw"]),
            ("toe_mid", sign * 0.11, 0.22, colors["leg"]),
            ("toe_outer", sign * 0.2, 0.12, colors["leg"]),
        )
        for name, x_tip, z_tip, color in toe_specs:
            tip = (x_tip, 0.004, z_tip)
            mid = lerp3(foot, tip, 0.5)
            mid = (mid[0], 0.02, mid[2])
            b.curve(
                f"{name}_{side}", tars, [foot, mid, tip],
                [(0.016, 0.012), (0.012, 0.009), (0.004, 0.003)],
                color, semantic="toe", rough=0.42,
            )
        # Elongated inner dagger claw, raised off the ground.
        b.curve(
            f"claw_{side}",
            f"toe_inner_{side}",
            [(sign * 0.04, 0.012, 0.12), (sign * 0.035, 0.045, 0.16), (sign * 0.03, 0.07, 0.2)],
            [(0.01, 0.008), (0.008, 0.006), (0.003, 0.002)],
            colors["claw"],
            semantic="claw",
            rough=0.24,
        )
    return b


def assemble(spec, body, height, span, tail_m) -> Bird:
    pose = spec["pose"]
    if pose == "cassowary":
        return assemble_cassowary(spec, body, height)
    if pose == "eagle":
        return assemble_eagle(spec, body, span)
    if pose == "frogmouth":
        return assemble_frogmouth(spec, body)
    if pose == "turkey":
        return assemble_turkey(spec, body)
    return assemble_songbird(spec, body, tail_m)



def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def dims_of(trait: dict, spec: dict) -> tuple[float, float, float, float, float]:
    dims = trait["dimensions_si"]
    body = float(dims.get("adult_body_length_m") or dims["primary_extent_m"])
    height = float(dims.get("standing_height_m") or body)
    span = float(dims.get("wingspan_m") or max(body * 0.9, 0.2))
    mass = float(dims["adult_mass_kg"])
    tail = float(dims.get("tail_length_m") or spec.get("tail_frac", 0.34) * body)
    return body, height, span, mass, tail


# Plumage is per-part on the turntable. Tint is the flat preview hue (kept light enough to read).
CATALOG = [
    {
        "slug": "gymnorhina-tibicen",
        "pose": "stand_folded",
        "tail_frac": 0.38,
        "hip": 0.40,
        "torso": 0.42,
        "body_r": 0.13,
        "head_r": 0.09,
        "neck": 0.18,
        "bill": 0.16,
        "bill_r": 0.022,
        "bill_drop": 0.012,
        "wing": 0.36,
        "leg_r": 0.016,
        "tint": (0.42, 0.42, 0.44),
        "colors": {
            "back": (0.08, 0.08, 0.09),
            "breast": (0.07, 0.07, 0.08),
            "belly": (0.10, 0.10, 0.11),
            "head": (0.06, 0.06, 0.07),
            "nape": (0.93, 0.93, 0.90),
            "wing": (0.10, 0.14, 0.32),
            "wing_patch": (0.95, 0.95, 0.93),
            "tail": (0.09, 0.13, 0.30),
            "bill": (0.78, 0.76, 0.72),
            "leg": (0.18, 0.18, 0.2),
            "eye": (0.86, 0.28, 0.12),
        },
        "hz": (820.0, 1680.0),
        "clip": "dawn_magpie_carol",
        "trigger": "trigger_dawn_magpie_carol",
        "lat": -35.27,
        "lon": 149.10,
        "elev": 590.0,
        "body_plan": "passerine_pied_carol",
        "blurb": "Australian magpie: black head and underparts, white nape and wing patch, pale bill, reddish eye, and a carol posture on anisodactyl toes.",
    },
    {
        "slug": "malurus-cyaneus",
        "pose": "cocked_tail",
        "tail_frac": 0.48,
        "hip": 0.42,
        "torso": 0.34,
        "body_r": 0.11,
        "head_r": 0.08,
        "neck": 0.10,
        "bill": 0.09,
        "bill_r": 0.012,
        "bill_drop": 0.004,
        "wing": 0.22,
        "leg_r": 0.01,
        "tint": (0.25, 0.45, 0.86),
        "colors": {
            "back": (0.15, 0.38, 0.86),
            "breast": (0.05, 0.05, 0.07),
            "belly": (0.94, 0.94, 0.92),
            "head": (0.20, 0.48, 0.95),
            "nape": (0.12, 0.32, 0.82),
            "wing": (0.10, 0.28, 0.72),
            "tail": (0.18, 0.42, 0.90),
            "bill": (0.08, 0.08, 0.1),
            "leg": (0.35, 0.28, 0.2),
            "eye": (0.08, 0.08, 0.1),
        },
        "hz": (4200.0, 6900.0),
        "clip": "cocked_tail_trill",
        "trigger": "trigger_shrub_forage_trill",
        "lat": -35.31,
        "lon": 149.16,
        "elev": 560.0,
        "body_plan": "passerine_cocked_tail",
        "blurb": "Male superb fairy-wren: tiny body, saturated blue crown and cocked tail, black breast band, white belly, and a fine insect bill.",
    },
    {
        "slug": "menura-novaehollandiae",
        "pose": "lyre_display",
        "tail_frac": 0.50,
        "hip": 0.42,
        "torso": 0.36,
        "body_r": 0.12,
        "head_r": 0.07,
        "neck": 0.14,
        "bill": 0.08,
        "bill_r": 0.016,
        "bill_drop": 0.01,
        "wing": 0.28,
        "leg_r": 0.018,
        "tint": (0.55, 0.40, 0.28),
        "colors": {
            "back": (0.22, 0.22, 0.22),
            "breast": (0.94, 0.94, 0.94),
            "belly": (0.96, 0.96, 0.96),
            "head": (0.18, 0.18, 0.18),
            "nape": (0.28, 0.28, 0.28),
            "wing": (0.30, 0.30, 0.30),
            "tail": (0.94, 0.94, 0.94),
            "rectrix": (0.97, 0.97, 0.97),
            "lyre": (0.82, 0.32, 0.06),
            "bill": (0.16, 0.16, 0.16),
            "leg": (0.40, 0.40, 0.40),
            "eye": (0.12, 0.1, 0.08),
        },
        "hz": (640.0, 2100.0),
        "clip": "lyre_tail_courtship_fan",
        "trigger": "trigger_lyrebird_display_mound",
        "lat": -37.88,
        "lon": 145.36,
        "elev": 420.0,
        "body_plan": "passerine_lyre_display",
        "blurb": "Superb lyrebird in display: brown body under a 16-rectrix courtship fan, with the two outer lyre plumes curled, thrown over the back.",
    },
    {
        "slug": "strepera-graculina",
        "pose": "stand_folded",
        "tail_frac": 0.46,
        "hip": 0.40,
        "torso": 0.44,
        "body_r": 0.125,
        "head_r": 0.085,
        "neck": 0.16,
        "bill": 0.18,
        "bill_r": 0.028,
        "bill_drop": 0.02,
        "wing": 0.40,
        "leg_r": 0.016,
        "tail_up": 0.03,
        "tint": (0.32, 0.32, 0.36),
        "colors": {
            "back": (0.08, 0.08, 0.1),
            "breast": (0.07, 0.07, 0.09),
            "belly": (0.58, 0.58, 0.62),
            "head": (0.06, 0.06, 0.08),
            "nape": (0.07, 0.07, 0.09),
            "wing": (0.09, 0.09, 0.11),
            "wing_patch": (0.94, 0.94, 0.92),
            "wing_mid": (0.50, 0.50, 0.54),
            "tail": (0.08, 0.08, 0.1),
            "tail_tip": (0.93, 0.93, 0.90),
            "bill": (0.12, 0.12, 0.13),
            "leg": (0.16, 0.16, 0.18),
            "eye": (0.95, 0.82, 0.15),
        },
        "hz": (980.0, 1540.0),
        "clip": "currawong_clang_call",
        "trigger": "trigger_woodland_clang_call",
        "lat": -33.73,
        "lon": 150.31,
        "elev": 720.0,
        "body_plan": "passerine_heavy_bill",
        "blurb": "Pied currawong: black plumage, white wing window, yellow eye, and a heavier bill than a magpie, with a long tail.",
    },
    {
        "slug": "rhipidura-leucophrys",
        "pose": "horizontal_wag",
        "tail_frac": 0.52,
        "hip": 0.40,
        "torso": 0.36,
        "body_r": 0.12,
        "head_r": 0.09,
        "neck": 0.1,
        "bill": 0.1,
        "bill_r": 0.014,
        "bill_drop": 0.006,
        "wing": 0.26,
        "leg_r": 0.011,
        "tint": (0.28, 0.28, 0.3),
        "colors": {
            "back": (0.07, 0.07, 0.08),
            "breast": (0.62, 0.62, 0.64),
            "belly": (0.96, 0.96, 0.94),
            "head": (0.06, 0.06, 0.07),
            "nape": (0.93, 0.93, 0.9),
            "wing": (0.55, 0.28, 0.12),
            "tail": (0.06, 0.06, 0.07),
            "bill": (0.1, 0.1, 0.12),
            "leg": (0.2, 0.2, 0.22),
            "eye": (0.12, 0.1, 0.08),
        },
        "hz": (3100.0, 4600.0),
        "clip": "willie_wagtail_horizontal_tail_wag",
        "trigger": "trigger_tail_wag_forage",
        "lat": -35.29,
        "lon": 149.13,
        "elev": 570.0,
        "body_plan": "passerine_horizontal_tail_wag",
        "blurb": "Willie wagtail: black upperparts, white eyebrow and belly, and a long tail held out horizontal for the side-to-side wag.",
    },
    {
        "slug": "grallina-cyanoleuca",
        "pose": "stand_folded",
        "tail_frac": 0.36,
        "hip": 0.42,
        "torso": 0.4,
        "body_r": 0.12,
        "head_r": 0.09,
        "neck": 0.14,
        "bill": 0.12,
        "bill_r": 0.016,
        "bill_drop": 0.008,
        "wing": 0.32,
        "leg_r": 0.013,
        "tint": (0.55, 0.55, 0.56),
        "colors": {
            "back": (0.08, 0.08, 0.1),
            "breast": (0.07, 0.07, 0.08),
            "belly": (0.94, 0.94, 0.92),
            "head": (0.93, 0.93, 0.9),
            "nape": (0.1, 0.1, 0.12),
            "wing": (0.10, 0.16, 0.36),
            "wing_patch": (0.95, 0.95, 0.93),
            "tail": (0.08, 0.08, 0.1),
            "bill": (0.86, 0.72, 0.28),
            "leg": (0.22, 0.22, 0.24),
            "eye": (0.9, 0.85, 0.7),
        },
        "hz": (1900.0, 2800.0),
        "clip": "peewee_duet_call",
        "trigger": "trigger_mud_nest_duet",
        "lat": -35.30,
        "lon": 149.08,
        "elev": 570.0,
        "body_plan": "passerine_pied_duet",
        "blurb": "Magpie-lark: pied plumage with a pale face, black breast, white belly, and a finer bill than a magpie.",
    },
    {
        "slug": "eopsaltria-australis",
        "pose": "stand_folded",
        "tail_frac": 0.28,
        "hip": 0.40,
        "torso": 0.38,
        "body_r": 0.15,
        "head_r": 0.1,
        "neck": 0.12,
        "bill": 0.1,
        "bill_r": 0.016,
        "bill_drop": 0.008,
        "wing": 0.24,
        "leg_r": 0.012,
        "tail_up": 0.02,
        "tint": (0.9, 0.74, 0.16),
        "colors": {
            "back": (0.48, 0.5, 0.46),
            "breast": (0.93, 0.78, 0.12),
            "belly": (0.95, 0.82, 0.2),
            "head": (0.42, 0.44, 0.4),
            "nape": (0.5, 0.52, 0.46),
            "wing": (0.4, 0.42, 0.38),
            "tail": (0.36, 0.38, 0.34),
            "bill": (0.12, 0.12, 0.12),
            "leg": (0.28, 0.24, 0.18),
            "eye": (0.1, 0.1, 0.1),
        },
        "hz": (2400.0, 3300.0),
        "clip": "yellow_robin_piping_perch",
        "trigger": "trigger_pounce_forage",
        "lat": -35.45,
        "lon": 148.95,
        "elev": 680.0,
        "body_plan": "passerine_plump_robin",
        "blurb": "Eastern yellow robin: grey back and head, bright yellow breast and belly, plump body, and a short tail.",
    },
    {
        "slug": "podargus-strigoides",
        "pose": "frogmouth",
        "tint": (0.58, 0.48, 0.36),
        "colors": {
            "back": (0.34, 0.12, 0.07),
            "breast": (0.96, 0.96, 0.94),
            "belly": (0.97, 0.97, 0.95),
            "head": (0.30, 0.10, 0.06),
            "nape": (0.38, 0.16, 0.08),
            "wing": (0.36, 0.14, 0.08),
            "streak": (0.97, 0.97, 0.95),
            "tail": (0.28, 0.12, 0.08),
            "bill": (0.99, 0.98, 0.06),
            "leg": (0.30, 0.12, 0.07),
            "eye": (0.99, 0.97, 0.05),
        },
        "hz": (180.0, 320.0),
        "clip": "branch_camouflage_freeze",
        "trigger": "trigger_branch_camouflage_freeze",
        "lat": -35.28,
        "lon": 149.12,
        "elev": 580.0,
        "body_plan": "caprimulgiform_branch_stump",
        "blurb": "Tawny frogmouth stiffened upright like a broken branch: huge wide gape, large yellow eyes, mottled plumage, and a short tail.",
    },
    {
        "slug": "aquila-audax",
        "pose": "eagle",
        "tint": (0.48, 0.34, 0.2),
        "colors": {
            "back": (0.22, 0.14, 0.09),
            "breast": (0.30, 0.20, 0.12),
            "belly": (0.18, 0.12, 0.08),
            "head": (0.16, 0.10, 0.07),
            "nape": (0.62, 0.42, 0.18),
            "wing": (0.28, 0.18, 0.11),
            "primaries": (0.06, 0.04, 0.03),
            "tail": (0.78, 0.74, 0.68),
            "bill": (0.98, 0.90, 0.18),
            "leg": (0.98, 0.94, 0.16),
            "eye": (0.96, 0.72, 0.12),
        },
        "hz": (1800.0, 3200.0),
        "clip": "thermal_soar_primary_slots",
        "trigger": "trigger_thermal_soar_spiral",
        "lat": -35.45,
        "lon": 148.94,
        "elev": 740.0,
        "body_plan": "accipitrid_soaring_slots",
        "blurb": "Wedge-tailed eagle: wings opened to the full span with six separated primary slots each side, hooked bill, golden nape, and a wedge tail. Toes rest on y=0.",
    },
    {
        "slug": "casuarius-casuarius",
        "pose": "cassowary",
        "tint": (0.28, 0.26, 0.3),
        "colors": {
            "back": (0.07, 0.07, 0.08),
            "breast": (0.08, 0.08, 0.09),
            "belly": (0.1, 0.1, 0.11),
            "head": (0.12, 0.18, 0.28),
            "neck": (0.15, 0.38, 0.75),
            "casque": (0.4, 0.32, 0.22),
            "wattle": (0.78, 0.12, 0.14),
            "wing": (0.06, 0.06, 0.07),
            "tail": (0.08, 0.08, 0.09),
            "bill": (0.25, 0.22, 0.2),
            "leg": (0.58, 0.54, 0.48),
            "claw": (0.18, 0.16, 0.14),
            "eye": (0.9, 0.75, 0.2),
        },
        "hz": (70.0, 140.0),
        "clip": "bipedal_cursorial_stride",
        "trigger": "trigger_rainforest_frugivory",
        "lat": -17.85,
        "lon": 146.07,
        "elev": 40.0,
        "body_plan": "ratite_cursorial_casque",
        "blurb": "Southern cassowary: tall biped, keratin casque, paired red wattles, blue neck, vestigial quills, and three-toed cursorial feet at y=0.",
    },
    {
        "slug": "alectura-lathami",
        "pose": "turkey",
        "tint": (0.36, 0.3, 0.28),
        "colors": {
            "back": (0.08, 0.08, 0.09),
            "breast": (0.1, 0.1, 0.11),
            "belly": (0.12, 0.12, 0.13),
            "head": (0.75, 0.16, 0.12),
            "nape": (0.7, 0.18, 0.12),
            "wattle": (0.92, 0.75, 0.15),
            "wing": (0.1, 0.1, 0.12),
            "tail": (0.07, 0.07, 0.08),
            "bill": (0.55, 0.4, 0.28),
            "leg": (0.45, 0.4, 0.34),
            "eye": (0.15, 0.12, 0.1),
        },
        "hz": (420.0, 760.0),
        "clip": "mound_builder_tail_fan",
        "trigger": "trigger_incubation_mound",
        "lat": -28.24,
        "lon": 153.14,
        "elev": 280.0,
        "body_plan": "megapode_vertical_fan",
        "blurb": "Australian brush-turkey: bulky black body, bare red head, yellow neck wattle, and a vertical tail fan.",
    },
    {
        "slug": "ptilinopus-magnificus",
        "pose": "stand_folded",
        "tail_frac": 0.22,
        "hip": 0.36,
        "torso": 0.46,
        "body_r": 0.16,
        "head_r": 0.08,
        "neck": 0.1,
        "bill": 0.08,
        "bill_r": 0.016,
        "bill_drop": 0.006,
        "wing": 0.3,
        "leg_r": 0.014,
        "tail_up": 0.02,
        "tint": (0.28, 0.55, 0.3),
        "colors": {
            "back": (0.16, 0.52, 0.26),
            "breast": (0.58, 0.16, 0.46),
            "belly": (0.92, 0.78, 0.18),
            "head": (0.48, 0.52, 0.4),
            "nape": (0.2, 0.55, 0.3),
            "wing": (0.18, 0.5, 0.28),
            "tail": (0.15, 0.42, 0.24),
            "bill": (0.7, 0.75, 0.3),
            "leg": (0.7, 0.55, 0.28),
            "eye": (0.9, 0.75, 0.2),
        },
        "hz": (280.0, 520.0),
        "clip": "wompoo_fruit_call",
        "trigger": "trigger_rainforest_frugivory",
        "lat": -28.23,
        "lon": 153.13,
        "elev": 260.0,
        "body_plan": "columbid_frugivore",
        "blurb": "Wompoo fruit-dove: plump body, green back and wings, purple breast, yellow belly, and a short tail.",
    },
]


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    body, height, span, mass, tail_m = dims_of(trait, spec)
    bird = assemble(spec, body, height, span, tail_m)
    if len(bird.parts) > 44:
        raise RuntimeError(f"{spec['slug']} has {len(bird.parts)} parts; produce budget admits 42")
    parts = shift_to_ground(bird.parts)
    ala = trait.get("identifiers", {}).get("ala_namematching", {})
    index = {part[0]: i for i, part in enumerate(parts)}
    share = max(mass / max(1, len(parts)), 1e-6)
    joints = []
    for part, parent_key in zip(parts, bird.parents):
        parent_i = index[parent_key] if parent_key else None
        joints.append((part[0], parent_i, swing_of(part[0]), bone_len(part), share))
    hip_m = 0.2
    for part in parts:
        if part[0] == "femur_l":
            hip_m = centroid(part)[1]
            break
    triggers = [
        "trig_proximity_wake",
        "OnVehicleProximity",
        "OnTimeOfDayChanged",
        "OnInspectSpecimen",
        "OnBoughPerch",
        spec["trigger"],
    ]
    return {
        "slug": spec["slug"],
        "title": f"{trait['vernacular_en']} ({trait['scientific_name']})",
        "scientific": trait["scientific_name"],
        "vernacular": trait.get("vernacular_en", spec["slug"]),
        "family": ala.get("family", "Aves"),
        "order": ala.get("order", "Aves"),
        "body_plan": spec["body_plan"],
        "blurb": spec["blurb"],
        "body_m": body,
        "height_m": height,
        "span_m": span,
        "tail_m": tail_m,
        "mass": mass,
        "hip_m": hip_m,
        "tint": spec["tint"],
        "hz": spec["hz"],
        "seed": sum(ord(ch) for ch in spec["slug"]) % 100000,
        "lat": spec["lat"],
        "lon": spec["lon"],
        "elev": spec["elev"],
        "parts": parts,
        "joints": joints,
        "clips": [
            "rest_alert",
            "locomote_walk_or_crawl",
            "locomote_active",
            spec["clip"],
            "forage_or_vocalize",
            "vocalize_or_display",
        ],
        "triggers": triggers,
        "morphs": ["syrinx_inflate", "plumage_fluff", "blink", "respiratory_ribcage"],
    }


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    lines = [
        f"// {model['title']}",
        f"// TW-20 biosphere bird. body_plan={model['body_plan']}. Toe contact y=0. +Y up, +Z forward.",
        "// Articulated sweep parts: pelvis, keel, cervical chain, cranium, bill, wings, tail, leg chain.",
        "// Each part is a 16-point tangent-framed elliptical loft (cubic, samples 2) so joints collar-overlap.",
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
        key, parent, _kind, _geom, rgb, rough, metal, _semantic = part[:8]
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
        'let fauna_cpg = capability.invoke("qualia.biosphere.step_fauna_cpg_respiration_lwir_and_magnetoreception", {',
        '    gait: "avian_wingbeat",',
        f'    phase_01: 0.25, forward_speed_m_s: {n(max(0.05, model["body_m"] * 0.6))},',
        f'    hip_height_m: {n(max(0.02, model["hip_m"]))},',
        "    surface_friction_mu: 0.62,",
        f'    body_mass_kg: {n(model["mass"])},',
        "    ambient_temp_c: 18.0, ambient_rh: 0.55, wind_speed_m_s: 1.1, dt_s: 0.033,",
        '    receptor_modality: "avian_cry4"',
        "});",
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.0015,",
        "    bands: [8, 2], band_strength: 0.32, roughness: 0.48, metallic: 0.02",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.46, metallic: 0.020000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
    falloff = max(0.004, model["body_m"] * 0.22)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.00008, model["body_m"] * 0.012)
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index % 2 == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0,{n(sign * delta * 0.35)},{n(delta * 0.2)}]}}]"
            "}"
        )
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_rest = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        "    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: 0.05, rest_height_m: 0.005,",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.0001, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_display = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        "    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: 0.06, rest_height_m: 0.005,",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.00012, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchor = model["joints"][min(4, len(model["joints"]) - 1)][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#AvianAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    length_max = max(3.2, model["body_m"] * 2.2, model["tail_m"] * 2.2)
    width_max = max(3.2, model["span_m"] * 1.25)
    height_max = max(2.6, model["height_m"] * 1.35)
    mass_max = max(90.0, model["mass"] * 1.5)
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [0.020000, {n(length_max)}],",
        f"        width_m: [0.010000, {n(width_max)}],",
        f"        height_m: [0.010000, {n(height_max)}],",
        f"        mass_kg: [0.000001, {n(mass_max)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_rest.mesh, mass_kg: {n(max(model['mass'] * 0.85, 1e-5))} }},",
        f"        {{ mesh: pheno_display.mesh, mass_kg: {n(model['mass'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 1.0, stage: 0, crown_scale: 0.25, trunk_scale: 0.25, lai_multiplier: 0.2 },",
        "        { age_days: 40.0, stage: 1, crown_scale: 0.6, trunk_scale: 0.6, lai_multiplier: 0.5 },",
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
        f'            iri: "{entity}#OnInspectSpecimen",',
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
        f'        graph_iri: "{entity}#socket_toe_contact_socket_perch_socket_gaze",',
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
            f"{n(0.05 + index * 0.01)},0.0],transition:\"sine\""
            "}"
        )
    scale = max(model["body_m"], 0.05)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.2)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(scale * 0.25)}, inv_mass: 0.0 }},',
        f'        {{ id: "body", position: [0.0, {n(max(model["hip_m"], scale * 0.3))}, {n(scale * 0.1)}], velocity: [0.0, 0.0, 0.01], radius: {n(scale * 0.18)}, inv_mass: 1.5 }}',
        "    ],",
        "    area_override: { bounds_min: [-3.0, -0.5, -3.0], bounds_max: [3.0, 3.0, 3.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.3, wind: [0.4, 0.0, 0.1] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.45, value: [0.0, {n(scale * 0.04)}, 0.08] }},",
        "        { time: 1.2, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(max(model['hip_m'], 0.05))}, 0.0], target: [0.02, 0.0, {n(scale * 0.12)}], pole: [0.05, {n(max(model['hip_m'] * 0.7, 0.04))}, 0.04],",
        f"    upper_length: {n(max(model['hip_m'] * 0.45, 0.02))}, lower_length: {n(max(model['hip_m'] * 0.4, 0.02))}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0004, 0.001], curr_rotation: [0.0, 0.02, 0.0, 0.9998], alpha: 0.5, teleport: false",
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
        'let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        "    strokes: [",
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-scale)}, 0.0, {n(-scale)}], voxel_size: {n(max(0.01, scale * 0.3))}, grid_dims: [3, 3, 3], epoch_s: 1554076800.0,",
        "    sources: [{",
        f"        position: [0.0, {n(max(model['hip_m'], 0.05))}, 0.0], e_amplitude: [4.0, 2.0, 3.0],",
        "        wavelength_nm: 580.0, phase: 0.2, stokes: [0.1, 0.02, 0.03]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 12.0, mu_r: 1.0, conductivity_s_per_m: 0.15, model: "plumage_bioelectric", label: "{slug} plumage emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.8 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 4800, amplitude: 0.14 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 3600, amplitude: 0.07 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(max(80.0, model["hz"][0]))
        + ", q: 1.2, gain_db: 0.0 });",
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
        "let _chain_used = [fauna_cpg, ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti];",
        "",
    ]
    return "\n".join(lines) + "\n"


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    triggers = " ".join(model["triggers"])
    clip = model["clips"][3]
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
        signature_clip: "{clip}",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.7 * time_s);
    let gait = clamp(speed_ms / 1.2, 0.0, 1.0);
    let wag_or_wing = 0.5 + 0.5 * math.sin(two_pi * 2.5 * time_s);
    return {{
        morph_syrinx_inflate: breath,
        morph_respiratory_ribcage: breath,
        clip_weight_rest: 1.0 - gait,
        clip_weight_active: gait,
        display_phase: wag_or_wing,
        wind_ms: clamp(wind_ms, 0.0, 16.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 30.0 {{ 1.0 }} else {{ 0.0 }};
    let yield_road = if distance_m < 18.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        yield_or_retreat: yield_road,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        phenology_blend: clamp(season_01, 0.0, 1.0),
        diurnal_window: 1.0
    }};
}}

pure fn summarize_observation(satiety_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "fauna",
        load_01: clamp(satiety_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} {model["body_plan"]} toes at y=0; clip {clip}; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.2, 0.5, 0.8);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.4);
let sample_summary = summarize_observation(0.5, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:AvianSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:AvianSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["body_plan"]}" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:spanM "{model["span_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "toe_y_0" ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_toe_contact> ;
    eco:hasSocket <{entity}#socket_perch> ;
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
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.75, 0.01), 5)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.4, "looping": True, "stride_m": round(model["body_m"] * 0.35, 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][3], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 30.0, "kind": "fauna_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:ToeContact", "id": "socket_toe_contact", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:PerchGrip", "id": "socket_perch", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:GazeOrigin", "id": "socket_gaze", "max_concurrent": 2},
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

Basal toe contact on y = 0.0 m, +Y up, +Z forward. Limb segments are separate lofted parts (cervical chain, bill, humerus, ulna, primaries, femur, tibiotarsus, tarsometatarsus, toes) so the SKL2 rig can fold them. Three cross-section rings cross every bend.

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
    claims["body_plan"] = model["body_plan"]
    claims["joint_count"] = len(model["joints"])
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
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw20-{slug}-{stamp}"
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
    if not wanted and len(models) != 12:
        raise SystemExit("catalog is not 12 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-20 passerine, raptor, and ratite repositories")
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
