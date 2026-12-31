#!/usr/bin/env python3
"""Reusable organic loft helpers for timeline-world refinement.

Modelled on biosphere-pipeline/upgrade_fauna_and_terrain.py and
upgrade_woody_and_grafted_flora.py. Rings are tangent-framed ellipses,
superellipses, or scalloped profiles with 16..24 vertices. Lofts are emitted
for hypermedia.manifold.loft with interpolation "cubic", samples 2..3, and
caps true. Joints carry a 15..25% radial collar overlap.

Preview renders must target dist/<slug>.10d (assembly.container_10d,
per-part canonical-SurfaceReading and canonical-MAT1), never the flat-tint
<slug>-pbr.10d twin.
"""
from __future__ import annotations

import math
import random
import subprocess
from pathlib import Path
from typing import Callable, Sequence

SYNTH_EXE = Path(r"C:\github\synth\target-prod\debug\synth.exe")
COLLAR_OVERLAP = 0.20  # within the required 15%..25% band
PREVIEW_VIEWS = (
    "three-quarter-view-assumed",
    "side-view-assumed",
    "front-view-assumed",
)

Vec3 = tuple[float, float, float]
Ring = list[list[float]]
Sections = list[Ring]


def add(a: Sequence[float], b: Sequence[float]) -> Vec3:
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a: Sequence[float], b: Sequence[float]) -> Vec3:
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def mul(a: Sequence[float], s: float) -> Vec3:
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a: Sequence[float], b: Sequence[float]) -> float:
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a: Sequence[float], b: Sequence[float]) -> Vec3:
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def norm(a: Sequence[float]) -> Vec3:
    length = math.sqrt(max(1e-12, dot(a, a)))
    return (a[0] / length, a[1] / length, a[2] / length)


def clamp_ring_k(k: int) -> int:
    k = int(k)
    if k < 16 or k > 24:
        raise ValueError(f"ring arity {k} is outside 16..24")
    return k


def clamp_samples(samples: int) -> int:
    samples = int(samples)
    if samples < 2 or samples > 3:
        raise ValueError("loft samples must be 2..3")
    return samples


def collar_scale(frac: float = COLLAR_OVERLAP) -> float:
    """Radial growth applied at a joint so the child ring overlaps the parent."""
    if frac < 0.15 or frac > 0.25:
        raise ValueError("collar overlap must stay inside 15%..25%")
    return 1.0 + frac


def with_collar(rx: float, ry: float, frac: float = COLLAR_OVERLAP) -> tuple[float, float]:
    scale = collar_scale(frac)
    return (max(0.0002, rx) * scale, max(0.0002, ry) * scale)


def frame_tangent(t: Sequence[float]) -> tuple[Vec3, Vec3, Vec3]:
    """Fauna-style frame: stable for spines that run fore-aft (+Z anterior)."""
    tangent = norm(t)
    lateral = (1.0, 0.0, 0.0) if abs(tangent[0]) < 0.88 else (0.0, 0.0, 1.0)
    normal = norm(cross(lateral, tangent))
    binormal = norm(cross(tangent, normal))
    return tangent, normal, binormal


def frame_tangent_up(t: Sequence[float]) -> tuple[Vec3, Vec3, Vec3]:
    """Woody-style frame: stable for upright trunks and vertical shafts."""
    tangent = norm(t)
    up = (0.0, 1.0, 0.0) if abs(tangent[1]) < 0.92 else (1.0, 0.0, 0.0)
    binormal = norm(cross(tangent, up))
    normal = norm(cross(binormal, tangent))
    return tangent, normal, binormal


def _point(center: Sequence[float], normal: Sequence[float], binormal: Sequence[float], x: float, y: float) -> list[float]:
    p = add(center, add(mul(normal, x), mul(binormal, y)))
    return [round(p[0], 5), round(p[1], 5), round(p[2], 5)]


def ellipse_ring(
    center: Sequence[float], normal: Sequence[float], binormal: Sequence[float],
    rx: float, ry: float, k: int = 20,
) -> Ring:
    k = clamp_ring_k(k)
    out: Ring = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        out.append(_point(center, normal, binormal, rx * math.cos(ang), ry * math.sin(ang)))
    return out


def superellipse_ring(
    center: Sequence[float], normal: Sequence[float], binormal: Sequence[float],
    rx: float, ry: float, k: int = 20, exponent: float = 2.6,
) -> Ring:
    """Chamfered coachwork section. exponent 2 is an ellipse; 3..4 approaches a rounded rectangle."""
    k = clamp_ring_k(k)
    exp = 2.0 / max(1.2, exponent)
    out: Ring = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        c, s = math.cos(ang), math.sin(ang)
        x = math.copysign(abs(c) ** exp, c) * rx
        y = math.copysign(abs(s) ** exp, s) * ry
        out.append(_point(center, normal, binormal, x, y))
    return out


def scalloped_ring(
    center: Sequence[float], normal: Sequence[float], binormal: Sequence[float],
    rx: float, ry: float, k: int = 20, lobes: int = 8, amplitude: float = 0.08,
) -> Ring:
    k = clamp_ring_k(k)
    out: Ring = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        wave = 1.0 + amplitude * math.cos(lobes * ang)
        out.append(_point(center, normal, binormal, rx * wave * math.cos(ang), ry * wave * math.sin(ang)))
    return out


def carapace_ring(
    center: Sequence[float], normal: Sequence[float], binormal: Sequence[float],
    rx: float, ry: float, k: int = 18,
) -> Ring:
    """Domed scute ring: rounded superellipse with a shallow hexagonal scallop."""
    k = clamp_ring_k(k)
    out: Ring = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        c, s = math.cos(ang), math.sin(ang)
        exp = 2.0 / 3.2
        wave = 1.0 + 0.045 * math.cos(6.0 * ang)
        x = math.copysign(abs(c) ** exp, c) * rx * wave
        y = math.copysign(abs(s) ** exp, s) * ry * wave
        out.append(_point(center, normal, binormal, x, y))
    return out


def corolla_ring(
    center: Sequence[float], normal: Sequence[float], binormal: Sequence[float],
    rx: float, ry: float, k: int = 20, petals: int = 5, amplitude: float = 0.42,
) -> Ring:
    return scalloped_ring(center, normal, binormal, rx, ry, k=k, lobes=petals, amplitude=amplitude)


def pileus_ring(
    center: Sequence[float], normal: Sequence[float], binormal: Sequence[float],
    rx: float, ry: float, k: int = 24, waves: int = 10, amplitude: float = 0.07,
) -> Ring:
    """Wavy infundibuliform margin. Not a square tabletop."""
    return scalloped_ring(center, normal, binormal, rx, ry, k=k, lobes=waves, amplitude=amplitude)


_RING_BUILDERS = {
    "ellipse": ellipse_ring,
    "superellipse": superellipse_ring,
    "scallop": scalloped_ring,
    "carapace": carapace_ring,
    "corolla": corolla_ring,
    "pileus": pileus_ring,
}


def loft_sections(
    spine_rxy: Sequence[tuple],
    k: int = 20,
    kind: str = "ellipse",
    frame: str = "lateral",
    collar_frac: float | None = None,
    **ring_kw,
) -> Sections:
    """spine_rxy items are (center, rx, ry). Optional collar_frac widens the first and last rings."""
    if kind not in _RING_BUILDERS:
        raise ValueError(f"unknown ring kind {kind}")
    builder = _RING_BUILDERS[kind]
    k = clamp_ring_k(k)
    frame_fn = frame_tangent_up if frame == "up" else frame_tangent
    points = [item[0] for item in spine_rxy]
    count = len(points)
    if count < 2:
        raise ValueError("a loft spine needs at least 2 stations")
    sections: Sections = []
    prev_normal: Vec3 | None = None
    for i, item in enumerate(spine_rxy):
        center, rx, ry = item[0], item[1], item[2]
        if collar_frac is not None and i in (0, count - 1):
            rx, ry = with_collar(rx, ry, collar_frac)
        if i == 0:
            tangent = sub(points[1], points[0])
        elif i == count - 1:
            tangent = sub(points[-1], points[-2])
        else:
            tangent = sub(points[i + 1], points[i - 1])
        _, normal, binormal = frame_fn(tangent)
        # A tangent wobble flips the frame 180 degrees and the cubic loft becomes a shard.
        if prev_normal is not None and dot(normal, prev_normal) < 0.0:
            normal = mul(normal, -1.0)
            binormal = mul(binormal, -1.0)
        prev_normal = normal
        sections.append(builder(center, normal, binormal, max(0.0002, rx), max(0.0002, ry), k, **ring_kw))
    return sections


def pileus_funnel_sections(
    apex: Sequence[float],
    axis: Sequence[float],
    height: float,
    r_inner: float,
    r_outer: float,
    k: int = 24,
    waves: int = 10,
    wave_amp: float = 0.08,
    stations: int = 6,
) -> Sections:
    """Curved funnel cap. Radius grows while the margin droops and ruffles."""
    axis_n = norm(axis)
    spine = []
    for i in range(stations):
        t = i / max(1, stations - 1)
        droop = height * (0.15 * t + 0.85 * t * t)
        center = add(apex, mul(axis_n, -droop))
        radius = r_inner + (r_outer - r_inner) * (t ** 0.85)
        amp = wave_amp * (t ** 1.4)
        spine.append((center, radius, radius, amp))
    # Rebuild with per-station wave amplitude.
    frame_fn = frame_tangent_up
    points = [item[0] for item in spine]
    sections: Sections = []
    for i, (center, rx, ry, amp) in enumerate(spine):
        if i == 0:
            tangent = sub(points[1], points[0])
        elif i == len(points) - 1:
            tangent = sub(points[-1], points[-2])
        else:
            tangent = sub(points[i + 1], points[i - 1])
        _, normal, binormal = frame_fn(tangent)
        sections.append(pileus_ring(center, normal, binormal, rx, ry, k=k, waves=waves, amplitude=amp))
    return sections


def gill_lamella_sections(
    origin: Sequence[float],
    radial: Sequence[float],
    length: float,
    height: float,
    thickness: float,
    k: int = 16,
    stations: int = 4,
) -> Sections:
    """One decurrent gill: a thin vertical ellipse run from the stipe toward the margin."""
    direction = norm((radial[0], 0.0, radial[2] if len(radial) > 2 else radial[1]))
    spine = []
    for i in range(stations):
        t = i / max(1, stations - 1)
        center = add(origin, mul(direction, length * t))
        center = (center[0], origin[1] - height * (0.25 + 0.75 * t), center[2])
        rx = max(0.0003, thickness * (1.05 - 0.35 * t))
        ry = max(0.0004, height * (0.55 + 0.45 * math.sin(math.pi * t)))
        spine.append((center, rx, ry))
    return loft_sections(spine, k=k, kind="ellipse", frame="up")


def gill_set(
    origin: Sequence[float],
    cap_radius: float,
    n: int = 28,
    height: float = 0.012,
    thickness: float = 0.0011,
    k: int = 16,
) -> list[Sections]:
    if n < 24:
        raise ValueError("bioluminescent gill fans need at least 24 lamellae")
    out = []
    for i in range(n):
        ang = 2.0 * math.pi * i / n
        radial = (math.cos(ang), 0.0, math.sin(ang))
        out.append(gill_lamella_sections(origin, radial, cap_radius * 0.92, height, thickness, k=k))
    return out


def torus_sections(
    center: Sequence[float],
    axis: Sequence[float],
    major_r: float,
    minor_r: float,
    major_k: int = 16,
    minor_k: int = 16,
) -> Sections:
    """Closed-enough toroidal sweep. minor_k may be 10 for a 16x10 steering ring."""
    major_k = clamp_ring_k(major_k)
    minor_k = int(minor_k)
    if minor_k < 10 or minor_k > 24:
        raise ValueError("torus minor ring must be 10..24 (round tube, not a 4-vertex slab)")
    axis_n = norm(axis)
    helper = (1.0, 0.0, 0.0) if abs(axis_n[0]) < 0.88 else (0.0, 1.0, 0.0)
    basis_b = norm(cross(axis_n, helper))
    basis_n = norm(cross(basis_b, axis_n))
    sections: Sections = []
    for i in range(major_k):
        ang = 2.0 * math.pi * i / major_k
        offset = add(mul(basis_n, math.cos(ang) * major_r), mul(basis_b, math.sin(ang) * major_r))
        station = add(center, offset)
        radial = norm(offset)
        tube_b = norm(cross(axis_n, radial))
        ring: Ring = []
        for j in range(minor_k):
            phi = 2.0 * math.pi * j / minor_k
            local = add(mul(radial, math.cos(phi) * minor_r), mul(axis_n, math.sin(phi) * minor_r))
            # minor_k may be 10, so build the ring directly instead of clamp_ring_k.
            p = add(station, local)
            ring.append([round(p[0], 5), round(p[1], 5), round(p[2], 5)])
        # tube_b is retained so the frame stays orthonormal if a caller inspects it.
        _ = tube_b
        sections.append(ring)
    return sections


def steering_wheel_sections(center: Sequence[float], radius: float = 0.18, tube_r: float = 0.012) -> Sections:
    """16-station toroidal wheel with a round minor ring (TR-02 allows a 16x10 tube)."""
    return torus_sections(center, (0.0, 0.15, 1.0), radius, tube_r, major_k=16, minor_k=10)


def coachwork_sections(
    stations: Sequence[tuple],
    k: int = 20,
    exponent: float = 2.8,
    collar_frac: float = COLLAR_OVERLAP,
) -> Sections:
    """stations: (center, half_width, half_height) along the vehicle long axis."""
    return loft_sections(
        stations, k=k, kind="superellipse", frame="lateral",
        collar_frac=collar_frac, exponent=exponent,
    )


def wheel_arch_flare_sections(
    center: Sequence[float],
    radius: float,
    tube_r: float,
    k_major: int = 18,
    k_tube: int = 16,
) -> Sections:
    return torus_sections(center, (1.0, 0.0, 0.0), radius, tube_r, major_k=k_major, minor_k=k_tube)


def bucket_seat_sections(
    origin: Sequence[float],
    width: float = 0.48,
    depth: float = 0.50,
    height: float = 0.34,
    k: int = 18,
) -> Sections:
    """Bolstered bucket: superellipse stations, wider at the hips, tall at the shoulders."""
    ox, oy, oz = origin
    stations = [
        ((ox, oy + height * 0.92, oz - depth * 0.08), width * 0.34, height * 0.10),
        ((ox, oy + height * 0.62, oz - depth * 0.02), width * 0.46, height * 0.16),
        ((ox, oy + height * 0.28, oz + depth * 0.08), width * 0.50, height * 0.18),
        ((ox, oy + height * 0.08, oz + depth * 0.28), width * 0.46, height * 0.08),
        ((ox, oy + 0.02, oz + depth * 0.42), width * 0.22, height * 0.035),
    ]
    return coachwork_sections(stations, k=k, exponent=2.4, collar_frac=0.18)


def five_spoke_sections(
    center: Sequence[float],
    radius: float = 0.22,
    inner: float = 0.07,
    spoke_half: float = 0.012,
    k: int = 16,
) -> list[Sections]:
    """Rim hoop plus five tapered spokes. Tyre rubber is a separate torus."""
    rim = torus_sections(center, (1.0, 0.0, 0.0), radius * 0.78, spoke_half * 1.35, major_k=20, minor_k=k)
    spokes = []
    for i in range(5):
        ang = 2.0 * math.pi * i / 5.0
        inner_p = (center[0], center[1] + math.cos(ang) * inner, center[2] + math.sin(ang) * inner)
        outer_p = (center[0], center[1] + math.cos(ang) * radius * 0.72, center[2] + math.sin(ang) * radius * 0.72)
        mid = (
            (inner_p[0] + outer_p[0]) * 0.5,
            (inner_p[1] + outer_p[1]) * 0.5,
            (inner_p[2] + outer_p[2]) * 0.5,
        )
        spokes.append(loft_sections(
            [(inner_p, spoke_half * 1.2, spoke_half * 0.7), (mid, spoke_half, spoke_half * 0.55), (outer_p, spoke_half * 0.8, spoke_half * 0.45)],
            k=k, kind="superellipse", frame="lateral", exponent=2.2,
        ))
    return [rim, *spokes]


def grow_arc(
    origin: Sequence[float],
    az: float,
    length: float,
    steps: int,
    pitch0: float = 0.35,
    droop: float = 0.35,
    wobble: float = 0.06,
    down: bool = False,
    rng: random.Random | None = None,
) -> list[Vec3]:
    pts = [tuple(origin)]
    p = tuple(origin)
    step = length / max(1, steps)
    sign = -1.0 if down else 1.0
    for i in range(1, steps + 1):
        u = i / steps
        phi = max(0.02, min(2.85, pitch0 + droop * (u ** 1.25)))
        waz = az + (rng.uniform(-wobble, wobble) if rng else 0.0)
        direction = norm((math.sin(phi) * math.cos(waz), sign * math.cos(phi), math.sin(phi) * math.sin(waz)))
        p = add(p, mul(direction, step))
        pts.append(p)
    return pts


def tube_sections(pts: Sequence[Sequence[float]], r0: float, r1: float, k: int = 16, bulge: float = 0.0) -> Sections:
    spine = []
    last = max(1, len(pts) - 1)
    for i, p in enumerate(pts):
        u = i / last
        radius = max(0.0004, r0 * (1.0 - u) + r1 * u + bulge * math.sin(math.pi * u))
        spine.append((tuple(p), radius, radius))
    return loft_sections(spine, k=k, kind="ellipse", frame="up")


def leaf_width(style: str, leaf_w: float) -> Callable[[float], float]:
    if style == "falcate":
        return lambda t, lw=leaf_w: lw * math.sin(math.pi * (t ** 0.72)) * (1.0 - 0.22 * t)
    if style == "pinnate":
        return lambda t, lw=leaf_w: lw * (0.35 + 0.65 * abs(math.sin(3.0 * math.pi * t))) * (1.0 - 0.2 * t * t)
    if style == "palmate":
        return lambda t, lw=leaf_w: lw * math.sin(math.pi * min(1.0, t ** 0.55)) * (0.65 + 0.35 * math.cos(4.0 * math.pi * t))
    if style == "fan":
        return lambda t, lw=leaf_w: lw * math.sin(math.pi * min(1.0, t ** 0.45))
    return lambda t, lw=leaf_w: lw * math.sin(math.pi * min(1.0, t ** 0.65)) * (1.0 - 0.12 * t)


def oriented_blade_sections(
    pts: Sequence[Sequence[float]],
    w_fn: Callable[[float], float],
    thick: float = 0.002,
    twist_rad: float = 0.0,
    k: int = 16,
) -> Sections:
    """3D-oriented foliar blade: 16..24-point flat ellipse, not a rectangular card."""
    sections: Sections = []
    last = max(1, len(pts) - 1)
    ct, st = math.cos(twist_rad), math.sin(twist_rad)
    for i, p in enumerate(pts):
        u = i / last
        if i == 0:
            tangent = sub(pts[1], pts[0])
        elif i == len(pts) - 1:
            tangent = sub(pts[-1], pts[-2])
        else:
            tangent = sub(pts[i + 1], pts[i - 1])
        _, n0, b0 = frame_tangent_up(tangent)
        binormal = add(mul(b0, ct), mul(n0, st))
        normal = add(mul(n0, ct), mul(b0, -st))
        width = max(0.001, w_fn(u))
        thin = max(0.0004, thick * (1.0 - 0.45 * u))
        sections.append(ellipse_ring(p, normal, binormal, width, thin, k))
    return sections


def foliar_budget(primary: int = 4, secondary_each: int = 3, twiglets_each: int = 2, leaves_each: int = 10) -> int:
    """Default eucalypt/palm planning budget. 4*3*2*10 = 240 blades, above the 220 floor."""
    total = primary * secondary_each * twiglets_each * leaves_each
    if total < 220:
        raise ValueError(f"foliar budget {total} is below 220 blades")
    return total


def fan_frond_sections(
    origin: Sequence[float],
    az: float,
    length: float,
    blade_w: float,
    pleats: int = 18,
    k: int = 16,
) -> list[Sections]:
    """Circular pleated fan: one petiole plus pleats radial blades (Licuala-style)."""
    if pleats < 12:
        raise ValueError("a pleated fan frond needs at least 12 blades")
    petiole = grow_arc(origin, az, length * 0.45, 3, pitch0=0.9, droop=0.15)
    parts = [tube_sections(petiole, length * 0.02, length * 0.008, k=k)]
    w_fn = leaf_width("fan", blade_w)
    for i in range(pleats):
        spread = (i - (pleats - 1) / 2.0) * (math.pi / max(8, pleats))
        blade = grow_arc(petiole[-1], az + spread, length * 0.62, 4, pitch0=1.15, droop=0.35)
        parts.append(oriented_blade_sections(blade, w_fn, thick=max(0.0015, blade_w * 0.05), twist_rad=spread * 0.25, k=k))
    return parts


def terminal_foliar_spray(
    origin: Sequence[float],
    shoot_az: float,
    twig_len: float,
    leaf_len: float,
    leaf_w: float,
    n_leaves: int,
    leaf_style: str = "falcate",
    pendulous: bool = False,
    rng: random.Random | None = None,
    k: int = 16,
) -> list[Sections]:
    """Terminal shoot, two twiglets, and 3D-oriented blades. Mirrors the woody exemplar topology."""
    rng = rng or random.Random(0)
    pitch0 = 1.55 if pendulous else 0.78
    droop = 0.75 if pendulous else 0.32
    twig = grow_arc(origin, shoot_az, twig_len, 4, pitch0=pitch0, droop=droop, wobble=0.08, rng=rng)
    parts = [tube_sections(twig, max(0.004, twig_len * 0.028), max(0.002, twig_len * 0.012), k=k)]
    axes = [twig]
    for fork in (-1, 1):
        faz = shoot_az + fork * 0.65
        sub = grow_arc(twig[min(2, len(twig) - 1)], faz, twig_len * 0.72, 3, pitch0=pitch0 + 0.12, droop=droop, rng=rng)
        parts.append(tube_sections(sub, max(0.003, twig_len * 0.018), max(0.0015, twig_len * 0.009), k=k))
        axes.append(sub)
    w_fn = leaf_width(leaf_style, leaf_w)
    produced = 0
    per_axis = max(1, n_leaves // max(1, len(axes)))
    for axis in axes:
        for li in range(per_axis):
            u = (li + 1) / (per_axis + 0.4)
            seg = u * (len(axis) - 1)
            si = min(len(axis) - 2, int(seg))
            frac = seg - si
            node = add(mul(axis[si], 1.0 - frac), mul(axis[si + 1], frac))
            laz = shoot_az + produced * 2.39996
            lpitch = (2.15 if pendulous else 1.05) + rng.uniform(-0.15, 0.15)
            blade = grow_arc(node, laz, leaf_len, 4, pitch0=lpitch, droop=0.45 if pendulous else 0.22, rng=rng)
            twist = (1.25 if leaf_style == "falcate" else 0.2) + rng.uniform(-0.15, 0.15)
            parts.append(oriented_blade_sections(
                blade, w_fn, thick=max(0.0015, leaf_w * 0.06), twist_rad=twist, k=k,
            ))
            produced += 1
    return parts


def fmt(obj) -> str:
    if isinstance(obj, bool):
        return "true" if obj else "false"
    if isinstance(obj, int) and not isinstance(obj, bool):
        return str(obj)
    if isinstance(obj, float):
        return f"{obj:.5f}"
    if isinstance(obj, str):
        return '"' + obj.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(obj, (list, tuple)):
        return "[" + ",".join(fmt(x) for x in obj) + "]"
    raise TypeError(type(obj))


class LoftPart:
    def __init__(
        self, key: str, sections: Sections, semantic_id: str, color: Sequence[float],
        roughness: float = 0.62, metallic: float = 0.0, parent: str | None = None,
        samples: int = 2,
    ):
        self.key = key
        self.sections = sections
        self.semantic_id = semantic_id
        self.color = list(color)
        self.roughness = roughness
        self.metallic = metallic
        self.parent = parent
        self.samples = clamp_samples(samples)
        for ring in sections:
            if len(ring) < 10:
                raise ValueError(f"{key} has a {len(ring)}-vertex ring; quad slabs are rejected")


class OrganicEmitter:
    """Emit cubic loft invokes plus a sweep_assembly_profile that keeps per-part colours."""

    def __init__(self, slug: str, title: str):
        self.slug = slug
        self.title = title
        self.lines = [
            f"// {title} ({slug}) — tangent-framed cubic organic loft",
            'requires [capability("capability.invoke")];',
            "",
        ]
        self.parts: list[tuple[str, str, LoftPart]] = []
        self.seq = 0

    def add_sections(self, part: LoftPart) -> str:
        self.seq += 1
        var = f"m_{part.key}_{self.seq}"
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:{fmt(part.sections)},interpolation:"cubic",samples:{part.samples},caps:true}});'
        )
        self.parts.append((part.key, var, part))
        return var

    def assembly_call(self) -> str:
        defs = []
        for key, var, part in self.parts:
            parent = f'parent:"{part.parent}",' if part.parent else ""
            rgba = [round(float(c), 4) for c in part.color]
            if len(rgba) == 3:
                rgba.append(1.0)
            defs.append(
                f'{{key:"{key}",{parent}mesh:{var},semantic_id:"{part.semantic_id}",'
                f'color:{fmt(rgba)},roughness:{part.roughness:.2f},metallic:{part.metallic:.2f},shading:"smooth"}}'
            )
        line = (
            f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
            f'{{title:{fmt(self.title)},parts:[{",".join(defs)}]}});'
        )
        self.lines.append(line)
        return line

    def source(self) -> str:
        if not any(line.startswith("let assembly =") for line in self.lines):
            self.assembly_call()
        return "\n".join(self.lines) + "\n"


def multimaterial_export_entries(slug: str) -> str:
    """assembly.container_10d keeps per-part colours. The pbr twin is a separate sealed container."""
    return (
        f'{{ key: "{slug}.10d", resource: assembly.container_10d }},\n'
        f'{{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},\n'
    )


def multi_zone_colour_stops(stops: Sequence[Sequence[float]], band_strength: float = 0.32, contrast: float = 0.28) -> dict:
    if band_strength < 0.25 or contrast < 0.22:
        raise ValueError("colour_map band_strength must be >= 0.25 and contrast >= 0.22")
    return {"stops": [list(s) for s in stops], "band_strength": band_strength, "contrast": contrast}


def multimaterial_preview_argv(repo: Path, slug: str, out_dir: Path, synth: Path | None = None) -> list[str]:
    asset = Path(repo) / "dist" / f"{slug}.10d"
    if asset.name.endswith("-pbr.10d"):
        raise ValueError("preview dist/<slug>.10d, not the flat-tint pbr twin")
    exe = Path(synth) if synth else SYNTH_EXE
    return [str(exe), "preview", "--asset", str(asset), "--out", str(out_dir)]


def render_multimaterial_previews(
    repo: Path,
    slug: str,
    *,
    synth: Path | None = None,
    copy_into_previews: bool = True,
) -> dict:
    """Run synth preview on the multi-material assembly container and copy the three studio views."""
    import tempfile

    repo = Path(repo)
    asset = repo / "dist" / f"{slug}.10d"
    if not asset.is_file():
        raise FileNotFoundError(f"missing multi-material container {asset}")
    exe = Path(synth) if synth else SYNTH_EXE
    if not exe.is_file():
        raise FileNotFoundError(f"synth preview binary missing: {exe}")
    with tempfile.TemporaryDirectory(prefix="tr-preview-") as tmp:
        out_dir = Path(tmp) / "native"
        argv = multimaterial_preview_argv(repo, slug, out_dir, exe)
        proc = subprocess.run(argv, capture_output=True, text=True, timeout=180)
        if proc.returncode != 0:
            raise RuntimeError((proc.stderr or proc.stdout or "synth preview failed")[-2000:])
        written = {}
        preview_dir = repo / "previews"
        preview_dir.mkdir(parents=True, exist_ok=True)
        for name in PREVIEW_VIEWS:
            src = out_dir / f"{name}.png"
            if not src.is_file():
                raise FileNotFoundError(f"synth preview did not write {name}.png")
            dest = preview_dir / f"{name}.png"
            if copy_into_previews:
                dest.write_bytes(src.read_bytes())
            written[name] = str(dest if copy_into_previews else src)
        receipt = out_dir / "review-receipt.json"
        if receipt.is_file() and copy_into_previews:
            (preview_dir / "review-receipt.json").write_bytes(receipt.read_bytes())
        return {"asset": str(asset), "returncode": proc.returncode, "views": written}


def _self_check() -> None:
    ring = ellipse_ring((0.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0), 0.2, 0.1, 20)
    if len(ring) != 20:
        raise SystemExit("ellipse ring arity drifted")
    spine = loft_sections([((0, 0, 0), 0.1, 0.08), ((0, 0.2, 0.1), 0.12, 0.09), ((0, 0.4, 0.05), 0.06, 0.05)], k=18, collar_frac=0.2)
    if any(len(s) != 18 for s in spine):
        raise SystemExit("spine ring arity drifted")
    gills = gill_set((0, 0.1, 0), 0.08, n=24)
    if len(gills) < 24:
        raise SystemExit("gill count below 24")
    if foliar_budget() < 220:
        raise SystemExit("foliar budget below 220")
    emitter = OrganicEmitter("example-organic", "Example organic loft")
    emitter.add_sections(LoftPart("body", spine, "UBERON:0002100", [0.4, 0.3, 0.2], samples=2))
    text = emitter.source()
    if 'interpolation:"cubic"' not in text or "samples:2" not in text:
        raise SystemExit("emitter dropped cubic samples")
    if "sweep_assembly_profile" not in text:
        raise SystemExit("emitter dropped assembly")
    argv = multimaterial_preview_argv(Path(r"C:\github\eco-intent\macropus-giganteus"), "macropus-giganteus", Path(r"C:\github\synth\target-prod\runs\tr00-preview-example"))
    if not argv[3].endswith("macropus-giganteus.10d") or argv[3].endswith("-pbr.10d"):
        raise SystemExit("preview argv must target the multi-material container")
    wheel = steering_wheel_sections((0.4, 0.9, 0.2))
    if len(wheel) != 16 or any(len(r) != 10 for r in wheel):
        raise SystemExit("steering ring is not 16x10")
    print("organic_loft_kit self-check passed")


if __name__ == "__main__":
    _self_check()
