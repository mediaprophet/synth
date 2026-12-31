#!/usr/bin/env python3
"""TW-04: five standalone Canberra parliamentary and civics landmarks.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured model per directory under C:\\github\\poiesis\\<slug>\\.
Produce staging stays create-only under synth target-prod\\runs. This script
does not commit, push, or edit forbidden trees.
"""
from __future__ import annotations

import argparse
import json
import math
import re
import shutil
import subprocess
import sys
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from hmc_v2_scaffold import (  # noqa: E402
    render_actuation_vibe,
    render_claims,
    render_custodianship_charter_n3,
    render_manifest_yaml,
    render_plenum_manifest,
)

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")
PACKET = "TW-04"


def r4(v: float) -> float:
    return round(float(v), 4)


def fmt_pt(p: tuple[float, float, float]) -> str:
    return f"[{r4(p[0]):.4f},{r4(p[1]):.4f},{r4(p[2]):.4f}]"


def ring_pts(x0: float, x1: float, y: float, z0: float, z1: float, k: int = 16) -> list[tuple[float, float, float]]:
    """16-point superellipse. Exponent ~2.3 on narrow members, ~3.5 on slabs."""
    if x1 < x0:
        x0, x1 = x1, x0
    if z1 < z0:
        z0, z1 = z1, z0
    cx = (x0 + x1) * 0.5
    cz = (z0 + z1) * 0.5
    rx = max((x1 - x0) * 0.5, 1e-4)
    rz = max((z1 - z0) * 0.5, 1e-4)
    exponent = 2.35 if min(rx, rz) * 2.0 < 0.8 else 3.5
    pts = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        c = math.cos(ang)
        s = math.sin(ang)
        ex = math.copysign(abs(c) ** (2.0 / exponent), c)
        ez = math.copysign(abs(s) ** (2.0 / exponent), s)
        pts.append((cx + rx * ex, y, cz + rz * ez))
    return pts


def box_sections(x0: float, x1: float, y0: float, y1: float, z0: float, z1: float) -> list[list[tuple[float, float, float]]]:
    if y1 < y0:
        y0, y1 = y1, y0
    dy = max(y1 - y0, 1e-4)
    plan = min(abs(x1 - x0), abs(z1 - z0))
    collar = plan < 1.8 and dy > max(0.4, plan * 1.3)
    yb = y0 + dy * 0.18
    yc = y1 - dy * 0.18
    if yb > yc:
        yb, yc = y0, y1
    if collar:
        cx = (x0 + x1) * 0.5
        cz = (z0 + z1) * 0.5
        hx = abs(x1 - x0) * 0.5 * 1.18
        hz = abs(z1 - z0) * 0.5 * 1.18
        return [
            ring_pts(cx - hx, cx + hx, y0, cz - hz, cz + hz),
            ring_pts(x0, x1, yb, z0, z1),
            ring_pts(x0, x1, yc, z0, z1),
            ring_pts(cx - hx, cx + hx, y1, cz - hz, cz + hz),
        ]
    inset = min(plan * 0.02, 0.25)
    if inset * 2.0 >= plan * 0.8:
        inset = plan * 0.08
    return [
        ring_pts(x0 + inset, x1 - inset, y0, z0 + inset, z1 - inset),
        ring_pts(x0, x1, yb, z0, z1),
        ring_pts(x0, x1, yc, z0, z1),
        ring_pts(x0 + inset, x1 - inset, y1, z0 + inset, z1 - inset),
    ]


def yaw_sections(cx: float, cz: float, hx: float, hz: float, y0: float, y1: float, yaw: float) -> list[list[tuple[float, float, float]]]:
    co, si = math.cos(yaw), math.sin(yaw)
    span = min(abs(hx), abs(hz)) * 2.0
    exponent = 2.4 if span < 0.8 else 3.4
    k = 16

    def ring(y: float, scale: float) -> list[tuple[float, float, float]]:
        pts = []
        for i in range(k):
            ang = 2.0 * math.pi * i / k
            c = math.cos(ang)
            s = math.sin(ang)
            lx = math.copysign(abs(c) ** (2.0 / exponent), c) * hx * scale
            lz = math.copysign(abs(s) ** (2.0 / exponent), s) * hz * scale
            pts.append((cx + co * lx - si * lz, y, cz + si * lx + co * lz))
        return pts

    dy = max(y1 - y0, 1e-4)
    return [ring(y0, 1.16), ring(y0 + dy * 0.2, 1.0), ring(y1 - dy * 0.2, 1.0), ring(y1, 1.16)]


def strut_sections(p0: tuple[float, float, float], p1: tuple[float, float, float], hx: float, hz: float) -> list[list[tuple[float, float, float]]]:
    secs = []
    for t, scale in ((0.0, 1.18), (0.18, 1.0), (0.82, 1.0), (1.0, 1.18)):
        x = p0[0] + (p1[0] - p0[0]) * t
        y = p0[1] + (p1[1] - p0[1]) * t
        z = p0[2] + (p1[2] - p0[2]) * t
        secs.append(ring_pts(x - hx * scale, x + hx * scale, y, z - hz * scale, z + hz * scale))
    return secs


def drum_sections(cx: float, cz: float, radius: float, y0: float, y1: float, n: int = 20) -> list[list[tuple[float, float, float]]]:
    n = 20 if n < 16 else min(24, n)

    def ring(y: float, rad: float) -> list[tuple[float, float, float]]:
        return [
            (cx + rad * math.cos(2 * math.pi * i / n), y, cz + rad * math.sin(2 * math.pi * i / n))
            for i in range(n)
        ]

    dy = max(y1 - y0, 1e-4)
    return [
        ring(y0, radius * 1.16),
        ring(y0 + dy * 0.2, radius),
        ring(y1 - dy * 0.2, radius),
        ring(y1, radius * 1.12),
    ]


def sheet_sections(x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, droop: float, billow: float) -> list[list[tuple[float, float, float]]]:
    secs = []
    k = 16
    for t in (0.0, 0.22, 0.78, 1.0):
        x = x0 + (x1 - x0) * t
        yy0 = y0 - droop * t
        yy1 = y1 - droop * t * 0.3
        shift = billow * math.sin(math.pi * t)
        zz0, zz1 = z0 + shift, z1 + shift
        cy = (yy0 + yy1) * 0.5
        cz = (zz0 + zz1) * 0.5
        ry = max(abs(yy1 - yy0) * 0.5, 1e-3)
        rz = max(abs(zz1 - zz0) * 0.5, 1e-3)
        scale = 1.16 if t < 0.05 or t > 0.95 else 1.0
        ring = []
        for i in range(k):
            ang = 2.0 * math.pi * i / k
            c = math.cos(ang)
            s = math.sin(ang)
            ex = math.copysign(abs(c) ** (2.0 / 2.6), c)
            ez = math.copysign(abs(s) ** (2.0 / 2.6), s)
            ring.append((x, cy + ry * ex * scale, cz + rz * ez * scale))
        secs.append(ring)
    return secs


def mound_sections(half_w: float, half_d: float, eave: float, peak: float, thick: float) -> list[list[tuple[float, float, float]]]:
    zs = [-half_d * 0.94, -half_d * 0.55, -half_d * 0.22, 0.0, half_d * 0.22, half_d * 0.55, half_d * 0.94]
    sections = []
    n = 9
    for z in zs:
        u = z / half_d
        span = 0.64 + 0.36 * max(0.0, 1.0 - u * u)
        peak_z = eave + (peak - eave) * max(0.0, 1.0 - u * u)
        outer = []
        inner = []
        for i in range(n):
            t = -1.0 + 2.0 * i / (n - 1)
            x = t * half_w * span
            y = eave + (peak_z - eave) * (1.0 - t * t)
            outer.append((x, y + thick, z))
        for i in range(n - 1, -1, -1):
            t = -1.0 + 2.0 * i / (n - 1)
            x = t * half_w * span * 0.96
            y = eave + (peak_z - eave) * (1.0 - t * t) + 0.08
            inner.append((x, y, z))
        sections.append(outer + inner)
    return sections


def tube_along(centers: list[tuple[float, float, float]], rx: float, ry: float, k: int = 16) -> list[list[tuple[float, float, float]]]:
    """Tangent-framed elliptical tube. End stations flare 18% so joints overlap."""
    m = len(centers)
    secs = []
    for i, p in enumerate(centers):
        if i == 0:
            tx, ty, tz = (centers[1][0] - p[0], centers[1][1] - p[1], centers[1][2] - p[2])
        elif i == m - 1:
            tx, ty, tz = (p[0] - centers[-2][0], p[1] - centers[-2][1], p[2] - centers[-2][2])
        else:
            nxt, prv = centers[i + 1], centers[i - 1]
            tx, ty, tz = (nxt[0] - prv[0], nxt[1] - prv[1], nxt[2] - prv[2])
        tl = math.sqrt(tx * tx + ty * ty + tz * tz) or 1e-6
        tx, ty, tz = tx / tl, ty / tl, tz / tl
        ux, uy, uz = (0.0, 1.0, 0.0) if abs(ty) < 0.92 else (1.0, 0.0, 0.0)
        bx = ty * uz - tz * uy
        by = tz * ux - tx * uz
        bz = tx * uy - ty * ux
        bl = math.sqrt(bx * bx + by * by + bz * bz) or 1.0
        bx, by, bz = bx / bl, by / bl, bz / bl
        nx = by * tz - bz * ty
        ny = bz * tx - bx * tz
        nz = bx * ty - by * tx
        u = i / max(1, m - 1)
        scale = 1.18 if u < 0.16 or u > 0.84 else 1.0
        ring = []
        for j in range(k):
            ang = 2.0 * math.pi * j / k
            c = math.cos(ang) * rx * scale
            s = math.sin(ang) * ry * scale
            ring.append((p[0] + bx * c + nx * s, p[1] + by * c + ny * s, p[2] + bz * c + nz * s))
        secs.append(ring)
    return secs


class Bounds:
    def __init__(self) -> None:
        self.mn = [1e9, 1e9, 1e9]
        self.mx = [-1e9, -1e9, -1e9]

    def add(self, x: float, y: float, z: float) -> None:
        self.mn[0] = min(self.mn[0], x)
        self.mn[1] = min(self.mn[1], y)
        self.mn[2] = min(self.mn[2], z)
        self.mx[0] = max(self.mx[0], x)
        self.mx[1] = max(self.mx[1], y)
        self.mx[2] = max(self.mx[2], z)

    def add_sections(self, sections: list[list[tuple[float, float, float]]]) -> None:
        for sec in sections:
            for p in sec:
                self.add(p[0], p[1], p[2])


class Build:
    def __init__(self) -> None:
        self.parts: list[dict] = []
        self.bounds = Bounds()

    def add(self, key: str, parent: str | None, sections: list, color: list[float], rough: float, metal: float, semantic: str) -> None:
        n = len(sections[0])
        if n < 3 or any(len(s) != n for s in sections):
            raise SystemExit(f"{key}: section point counts differ")
        self.bounds.add_sections(sections)
        self.parts.append({
            "key": key,
            "parent": parent,
            "sections": sections,
            "color": color,
            "rough": rough,
            "metal": metal,
            "semantic": semantic,
        })

    def box(self, key, parent, x0, x1, y0, y1, z0, z1, color, rough, metal, semantic) -> None:
        self.add(key, parent, box_sections(x0, x1, y0, y1, z0, z1), color, rough, metal, semantic)


STONE = [0.72, 0.70, 0.64, 1.0]
WHITE = [0.91, 0.90, 0.86, 1.0]
TIMBER = [0.40, 0.26, 0.14, 1.0]
GLASS = [0.16, 0.32, 0.40, 1.0]
STEEL = [0.74, 0.76, 0.78, 1.0]
TURF = [0.36, 0.44, 0.30, 1.0]
OCHRE = [0.62, 0.40, 0.22, 1.0]
CANVAS = [0.78, 0.70, 0.54, 1.0]
BRONZE = [0.62, 0.44, 0.22, 1.0]


def build_parliament(b: Build) -> None:
    b.box("foundation_plinth", None, -50, 50, 0.0, 0.28, -36, 64, STONE, 0.88, 0.04, "made:FoundationPlinth#foundation_plinth")
    b.box("approach_terrace", "foundation_plinth", -40, 40, 0.28, 0.55, 24, 50, [0.78, 0.76, 0.70, 1.0], 0.8, 0.05, "made:TerracePaving#approach_terrace")
    b.add("curved_roof_membrane", "foundation_plinth", mound_sections(46, 30, 0.02, 15.2, 0.85), TURF, 0.78, 0.02, "made:TurfRoofMembrane#curved_roof_membrane")
    b.box("entry_wall_l", "approach_terrace", -24, -2.6, 0.55, 8.4, 33.4, 34.3, WHITE, 0.55, 0.06, "made:BuildingEnvelope#entry_wall_l")
    b.box("entry_wall_r", "approach_terrace", 2.6, 24, 0.55, 8.4, 33.4, 34.3, WHITE, 0.55, 0.06, "made:BuildingEnvelope#entry_wall_r")
    b.box("entry_header", "approach_terrace", -2.6, 2.6, 3.7, 8.4, 33.4, 34.3, WHITE, 0.55, 0.06, "made:DoorHeader#entry_header")
    b.box("door_leaf_l", "entry_wall_l", -2.45, -0.08, 0.6, 3.55, 33.55, 34.15, TIMBER, 0.5, 0.08, "made:EntryDoor#door_leaf_l")
    b.box("door_leaf_r", "entry_wall_r", 0.08, 2.45, 0.6, 3.55, 33.55, 34.15, TIMBER, 0.5, 0.08, "made:EntryDoor#door_leaf_r")
    b.box("foyer_transom", "entry_header", -2.3, 2.3, 3.65, 5.1, 33.45, 33.7, GLASS, 0.1, 0.2, "made:Window#foyer_transom")
    b.box("foyer_floor", "foundation_plinth", -8, 8, 0.3, 0.48, 22, 33.2, [0.55, 0.48, 0.38, 1.0], 0.6, 0.05, "made:FoyerFloor#foyer_floor")
    b.box("verandah_beam", "approach_terrace", -32, 32, 8.15, 9.35, 37.6, 42.4, WHITE, 0.48, 0.08, "made:GreatVerandah#verandah_beam")
    xs = [-28, -21, -14, -7.2, 7.2, 14, 21, 28]
    for i, x in enumerate(xs):
        b.box(f"verandah_column_{i}", "verandah_beam", x - 0.48, x + 0.48, 0.55, 8.2, 38.6, 39.7, WHITE, 0.45, 0.07, f"made:VerandahColumn#verandah_column_{i}")
    b.box("window_band_l", "entry_wall_l", -18, -6, 1.4, 3.3, 34.15, 34.45, GLASS, 0.1, 0.22, "made:Window#window_band_l")
    b.box("window_band_r", "entry_wall_r", 6, 18, 1.4, 3.3, 34.15, 34.45, GLASS, 0.1, 0.22, "made:Window#window_band_r")
    for i, x in enumerate((-16.5, -12.5, -8.5, 8.5, 12.5, 16.5)):
        b.box(f"mullion_{i}", "window_band_l" if x < 0 else "window_band_r", x - 0.14, x + 0.14, 1.35, 3.35, 34.28, 34.62, WHITE, 0.42, 0.08, f"made:WindowMullion#mullion_{i}")
    bow = []
    for i in range(7):
        u = i / 6.0
        bow.append((-36.0 + 72.0 * u, 2.05 + 1.1 * math.sin(math.pi * u), 26.5 + 7.5 * math.sin(math.pi * u)))
    b.add("boomerang_wall", "foundation_plinth", tube_along(bow, 0.42, 1.55, 16), WHITE, 0.5, 0.06, "made:BoomerangWall#boomerang_wall")
    for i, x in enumerate((-16, -8, 8, 16)):
        b.add(
            f"sun_louvre_{i}", "verandah_beam",
            yaw_sections(x, 39.4, 1.6, 0.08, 8.05, 8.55, 0.5 if i % 2 == 0 else -0.5),
            [0.82, 0.80, 0.74, 1.0], 0.4, 0.35, f"made:SunLouvre#sun_louvre_{i}",
        )
    b.add("forecourt_disc", "foundation_plinth", drum_sections(0, 56, 13.5, 0.28, 0.48, 20), OCHRE, 0.7, 0.06, "made:ForecourtPaving#forecourt_disc")
    b.add("forecourt_band_crimson", "forecourt_disc", drum_sections(0, 56, 11.0, 0.48, 0.6, 20), [0.62, 0.16, 0.14, 1.0], 0.48, 0.08, "made:ForecourtPaving#forecourt_band_crimson")
    b.add("forecourt_ring", "forecourt_disc", drum_sections(0, 56, 8.2, 0.48, 0.62, 20), [0.86, 0.82, 0.72, 1.0], 0.55, 0.08, "made:ForecourtPaving#forecourt_ring")
    b.add("forecourt_band_green", "forecourt_disc", drum_sections(0, 56, 5.6, 0.5, 0.64, 20), [0.12, 0.34, 0.22, 1.0], 0.5, 0.06, "made:ForecourtPaving#forecourt_band_green")
    b.add("forecourt_centre", "forecourt_disc", drum_sections(0, 56, 3.2, 0.62, 0.78, 20), [0.12, 0.12, 0.13, 1.0], 0.45, 0.2, "made:ForecourtPaving#forecourt_centre")
    feet = [(7.5, 14.6, 7.5), (7.5, 14.6, -7.5), (-7.5, 14.6, 7.5), (-7.5, 14.6, -7.5)]
    hub = (0.0, 38.0, 0.0)
    for i, foot in enumerate(feet):
        b.add(f"flagmast_leg_{i}", "curved_roof_membrane", strut_sections(foot, hub, 0.32, 0.32), STEEL, 0.28, 0.86, f"made:FlagmastLeg#flagmast_leg_{i}")
    b.box("flagmast_pole", "flagmast_leg_0", -0.42, 0.42, 38.0, 81.0, -0.42, 0.42, STEEL, 0.24, 0.9, "made:Flagmast#flagmast_pole")
    b.add("flag_cloth", "flagmast_pole", sheet_sections(0.15, 16.5, 66.0, 78.5, 0.55, 0.72, 2.4, 1.1), [0.02, 0.12, 0.38, 1.0], 0.55, 0.02, "made:FlagCloth#flag_cloth")
    for i, (x, y) in enumerate(((3.2, 74.5), (8.0, 72.0), (10.5, 75.5), (12.8, 71.2), (14.6, 74.0))):
        b.box(f"flag_star_{i}", "flag_cloth", x, x + 0.7, y, y + 0.7, 0.72, 0.92, [0.95, 0.95, 0.92, 1.0], 0.35, 0.1, f"made:FlagMark#flag_star_{i}")
    b.box("story_plaque", "forecourt_disc", -1.2, 1.2, 0.36, 1.15, 66.2, 66.7, BRONZE, 0.42, 0.55, "made:StoryPlaque#story_plaque")


def build_old_parliament(b: Build) -> None:
    b.box("foundation_plinth", None, -40, 40, 0.0, 0.25, -12, 22, STONE, 0.86, 0.04, "made:FoundationPlinth#foundation_plinth")
    for i in range(5):
        y0 = i * 0.28
        y1 = (i + 1) * 0.28
        z1 = 21.5 - i * 0.15
        z0 = z1 - 1.35
        half = 14.5 - i * 0.35
        parent = "foundation_plinth" if i == 0 else f"terrace_step_{i-1}"
        b.box(f"terrace_step_{i}", parent, -half, half, y0, y1, z0, z1, [0.8, 0.78, 0.72, 1.0], 0.78, 0.05, f"made:EntrySteps#terrace_step_{i}")
    b.box("structural_shell", "foundation_plinth", -36, 36, 1.4, 11.2, -8, 10.2, WHITE, 0.5, 0.05, "made:BuildingEnvelope#structural_shell")
    b.box("roof_slab", "structural_shell", -34, 34, 11.2, 12.6, -6.5, 9.2, [0.42, 0.46, 0.40, 1.0], 0.62, 0.12, "made:RoofSlab#roof_slab")
    b.box("parapet", "roof_slab", -36.2, 36.2, 11.15, 12.15, 9.6, 10.5, WHITE, 0.48, 0.06, "made:Parapet#parapet")
    b.box("window_band_l", "structural_shell", -30, -10, 3.2, 6.4, 10.05, 10.4, GLASS, 0.1, 0.22, "made:Window#window_band_l")
    b.box("window_band_r", "structural_shell", 10, 30, 3.2, 6.4, 10.05, 10.4, GLASS, 0.1, 0.22, "made:Window#window_band_r")
    b.box("window_upper_l", "structural_shell", -28, -12, 7.2, 9.4, 10.05, 10.35, GLASS, 0.1, 0.22, "made:Window#window_upper_l")
    b.box("window_upper_r", "structural_shell", 12, 28, 7.2, 9.4, 10.05, 10.35, GLASS, 0.1, 0.22, "made:Window#window_upper_r")
    for i, x in enumerate((-6.4, -3.8, -1.4, 1.4, 3.8, 6.4)):
        b.box(f"portico_column_{i}", "structural_shell", x - 0.42, x + 0.42, 1.4, 9.6, 10.5, 12.3, WHITE, 0.42, 0.06, f"made:PorticoColumn#portico_column_{i}")
    b.box("portico_entablature", "portico_column_0", -8.2, 8.2, 9.55, 11.35, 10.2, 12.8, WHITE, 0.4, 0.07, "made:Entablature#portico_entablature")
    b.box("door_leaf_l", "structural_shell", -1.7, -0.08, 1.45, 4.15, 10.15, 10.55, TIMBER, 0.48, 0.08, "made:EntryDoor#door_leaf_l")
    b.box("door_leaf_r", "structural_shell", 0.08, 1.7, 1.45, 4.15, 10.15, 10.55, TIMBER, 0.48, 0.08, "made:EntryDoor#door_leaf_r")
    b.box("door_fanlight", "structural_shell", -1.7, 1.7, 4.2, 5.3, 10.1, 10.35, GLASS, 0.1, 0.2, "made:Window#door_fanlight")
    b.box("foyer_floor", "structural_shell", -6, 6, 1.42, 1.55, 2.0, 9.8, [0.5, 0.42, 0.32, 1.0], 0.58, 0.05, "made:FoyerFloor#foyer_floor")
    b.box("flagpole", "roof_slab", -0.12, 0.12, 12.6, 20.5, -0.12, 0.12, STEEL, 0.3, 0.8, "made:Flagpole#flagpole")
    b.add("flag_cloth", "flagpole", sheet_sections(0.3, 3.4, 17.6, 20.2, 0.12, 0.22, 0.35, 0.2), [0.05, 0.14, 0.36, 1.0], 0.5, 0.04, "made:FlagCloth#flag_cloth")
    for i, x in enumerate((-18, 18)):
        b.add(
            f"sun_louvre_{i}", "parapet",
            yaw_sections(x, 11.1, 2.2, 0.08, 8.6, 8.85, 0.4),
            WHITE, 0.4, 0.3, f"made:SunLouvre#sun_louvre_{i}",
        )
    b.box("story_plaque", "terrace_step_4", -1.4, 1.4, 1.4, 2.15, 16.2, 16.55, BRONZE, 0.4, 0.6, "made:StoryPlaque#story_plaque")


def _shelter(b: Build, tag: str, cx: float, cz: float, parent: str) -> None:
    b.box(f"{tag}_pallet", parent, cx - 2.3, cx + 2.3, 0.16, 0.34, cz - 2.0, cz + 2.0, TIMBER, 0.62, 0.05, f"made:ShelterPallet#{tag}_pallet")
    b.box(f"{tag}_wall_l", f"{tag}_pallet", cx - 2.2, cx - 2.02, 0.34, 2.55, cz - 1.9, cz + 1.9, CANVAS, 0.7, 0.02, f"made:CanvasWall#{tag}_wall_l")
    b.box(f"{tag}_wall_r", f"{tag}_pallet", cx + 2.02, cx + 2.2, 0.34, 2.55, cz - 1.9, cz + 1.9, CANVAS, 0.7, 0.02, f"made:CanvasWall#{tag}_wall_r")
    b.box(f"{tag}_wall_back", f"{tag}_pallet", cx - 2.2, cx + 2.2, 0.34, 2.55, cz - 2.0, cz - 1.82, CANVAS, 0.7, 0.02, f"made:CanvasWall#{tag}_wall_back")
    b.box(f"{tag}_roof", f"{tag}_wall_l", cx - 2.55, cx + 2.55, 2.5, 2.72, cz - 2.25, cz + 2.25, [0.62, 0.50, 0.34, 1.0], 0.66, 0.04, f"made:CanvasRoof#{tag}_roof")
    b.box(f"{tag}_flap", f"{tag}_roof", cx - 0.85, cx + 0.85, 0.36, 2.15, cz + 1.85, cz + 2.02, [0.70, 0.58, 0.40, 1.0], 0.68, 0.03, f"made:EntryDoor#{tag}_flap")


def build_embassy(b: Build) -> None:
    b.box("foundation_plinth", None, -16, 16, 0.0, 0.16, -10, 12, OCHRE, 0.84, 0.03, "made:CeremonialPaving#foundation_plinth")
    _shelter(b, "shelter_w", -6.2, -1.5, "foundation_plinth")
    _shelter(b, "shelter_c", 0.0, 1.2, "foundation_plinth")
    _shelter(b, "shelter_e", 6.2, -1.5, "foundation_plinth")
    b.add("hearth_ring", "foundation_plinth", drum_sections(0.0, -4.6, 1.15, 0.16, 0.55, 10), [0.28, 0.26, 0.24, 1.0], 0.8, 0.08, "made:HearthRing#hearth_ring")
    b.add("hearth_ember", "hearth_ring", drum_sections(0.0, -4.6, 0.28, 0.55, 0.78, 8), [0.95, 0.38, 0.08, 1.0], 0.4, 0.05, "made:HearthEmber#hearth_ember")
    b.box("flagpole_aboriginal", "foundation_plinth", -3.35, -3.05, 0.16, 7.4, 4.3, 4.6, STEEL, 0.32, 0.7, "made:Flagpole#flagpole_aboriginal")
    b.box("flag_aboriginal_black", "flagpole_aboriginal", -3.05, -0.35, 5.7, 7.15, 4.55, 4.68, [0.02, 0.02, 0.025, 1.0], 0.5, 0.04, "made:FlagCloth#flag_aboriginal_black")
    b.box("flag_aboriginal_red", "flagpole_aboriginal", -3.05, -0.35, 4.2, 5.68, 4.55, 4.68, [0.72, 0.08, 0.08, 1.0], 0.5, 0.04, "made:FlagCloth#flag_aboriginal_red")
    b.add("flag_aboriginal_sun", "flag_aboriginal_black", drum_sections(-1.7, 4.72, 0.42, 5.35, 5.85, 8), [0.92, 0.74, 0.12, 1.0], 0.4, 0.1, "made:FlagMark#flag_aboriginal_sun")
    b.box("flagpole_tsi", "foundation_plinth", 3.05, 3.35, 0.16, 7.4, 4.3, 4.6, STEEL, 0.32, 0.7, "made:Flagpole#flagpole_tsi")
    b.box("flag_tsi_green", "flagpole_tsi", 0.4, 3.05, 5.85, 7.15, 4.55, 4.68, [0.05, 0.45, 0.22, 1.0], 0.5, 0.04, "made:FlagCloth#flag_tsi_green")
    b.box("flag_tsi_white", "flagpole_tsi", 0.4, 3.05, 5.55, 5.85, 4.55, 4.68, [0.94, 0.94, 0.9, 1.0], 0.45, 0.05, "made:FlagCloth#flag_tsi_white")
    b.box("flag_tsi_blue", "flagpole_tsi", 0.4, 3.05, 4.2, 5.55, 4.55, 4.68, [0.08, 0.22, 0.62, 1.0], 0.5, 0.04, "made:FlagCloth#flag_tsi_blue")
    b.box("notice_l", "foundation_plinth", -12.5, -12.2, 0.2, 2.1, -2.2, 1.6, TIMBER, 0.6, 0.05, "made:Noticeboard#notice_l")
    b.box("notice_l_panel", "notice_l", -12.2, -11.95, 0.7, 1.9, -1.8, 1.2, [0.93, 0.90, 0.82, 1.0], 0.55, 0.02, "made:NoticePanel#notice_l_panel")
    b.box("notice_r", "foundation_plinth", 12.2, 12.5, 0.2, 2.1, -2.2, 1.6, TIMBER, 0.6, 0.05, "made:Noticeboard#notice_r")
    b.box("notice_r_panel", "notice_r", 11.95, 12.2, 0.7, 1.9, -1.8, 1.2, [0.93, 0.90, 0.82, 1.0], 0.55, 0.02, "made:NoticePanel#notice_r_panel")
    b.box("story_plaque", "foundation_plinth", -0.8, 0.8, 0.16, 0.7, 8.2, 8.7, BRONZE, 0.4, 0.58, "made:StoryPlaque#story_plaque")
    b.box("chroma_canopy", "foundation_plinth", -5.6, 5.6, 3.05, 3.7, 1.4, 8.4, [0.10, 0.28, 0.74, 1.0], 0.32, 0.14, "made:Canopy#chroma_canopy")


def build_reconciliation(b: Build) -> None:
    b.box("foundation_plinth", None, -56, 56, 0.0, 0.22, -8, 8, [0.8, 0.78, 0.74, 1.0], 0.7, 0.06, "made:PromenadePaving#foundation_plinth")
    b.box("central_channel", "foundation_plinth", -52, 52, 0.22, 0.32, -1.1, 1.1, [0.45, 0.48, 0.5, 1.0], 0.35, 0.25, "made:ReflectingChannel#central_channel")
    heights = [5.2, 8.4, 11.2, 7.1, 10.4, 6.3, 9.0]
    for i, (x, h) in enumerate(zip((-42, -28, -14, 0, 14, 28, 42), heights)):
        yaw = 0.42 if i % 2 == 0 else -0.42
        b.box(f"sliver_plinth_{i}", "foundation_plinth", x - 0.7, x + 0.7, 0.22, 0.55, -1.5, 1.5, STONE, 0.6, 0.1, f"made:SculpturePlinth#sliver_plinth_{i}")
        b.add(
            f"sliver_blade_{i}", f"sliver_plinth_{i}",
            yaw_sections(x, 0.0, 0.07, 1.35, 0.55, h, yaw),
            STEEL, 0.22, 0.88, f"made:SculpturalSliver#sliver_blade_{i}",
        )
    b.box("door_leaf_l", "foundation_plinth", -2.4, -0.08, 0.22, 1.7, 6.4, 6.62, TIMBER, 0.5, 0.08, "made:EntryDoor#door_leaf_l")
    b.box("door_leaf_r", "foundation_plinth", 0.08, 2.4, 0.22, 1.7, 6.4, 6.62, TIMBER, 0.5, 0.08, "made:EntryDoor#door_leaf_r")
    b.box("gate_header", "foundation_plinth", -2.6, 2.6, 1.65, 2.05, 6.3, 6.75, STEEL, 0.3, 0.7, "made:GateHeader#gate_header")
    for i, x in enumerate((-20, 20)):
        b.box(f"story_plinth_{i}", "foundation_plinth", x - 0.8, x + 0.8, 0.22, 1.15, 3.4, 4.3, BRONZE, 0.38, 0.62, f"made:StoryPlaque#story_plinth_{i}")
    b.box("story_plaque", "foundation_plinth", -0.7, 0.7, 0.32, 1.05, -6.6, -6.15, BRONZE, 0.38, 0.62, "made:StoryPlaque#story_plaque")
    b.add("sun_louvre_0", "gate_header", yaw_sections(-8, 5.2, 1.4, 0.06, 1.2, 1.38, 0.6), STEEL, 0.3, 0.7, "made:SunLouvre#sun_louvre_0")


def build_federation(b: Build) -> None:
    b.box("foundation_plinth", None, -14, 14, 0.0, 0.2, -8, 12, [0.76, 0.74, 0.68, 1.0], 0.75, 0.05, "made:FoundationPlinth#foundation_plinth")
    for i in range(3):
        parent = "foundation_plinth" if i == 0 else f"stage_step_{i-1}"
        b.box(
            f"stage_step_{i}", parent,
            -8 + i * 0.3, 8 - i * 0.3, 0.2 + i * 0.22, 0.42 + i * 0.22,
            6.5 - i * 1.15, 8.3 - i * 0.2,
            [0.7, 0.66, 0.58, 1.0], 0.7, 0.05, f"made:EntrySteps#stage_step_{i}",
        )
    b.box("stage_deck", "foundation_plinth", -9, 9, 0.86, 1.12, -4.5, 5.2, [0.55, 0.36, 0.2, 1.0], 0.58, 0.06, "made:StageDeck#stage_deck")
    b.box("backdrop", "stage_deck", -9.2, 9.2, 1.12, 5.4, -4.7, -4.15, [0.16, 0.18, 0.2, 1.0], 0.5, 0.12, "made:Backdrop#backdrop")
    for i, (x, z) in enumerate(((-7.4, -3.2), (7.4, -3.2), (-7.4, 3.6), (7.4, 3.6))):
        b.box(f"canopy_post_{i}", "stage_deck", x - 0.18, x + 0.18, 1.12, 5.15, z - 0.18, z + 0.18, WHITE, 0.4, 0.2, f"made:CanopyPost#canopy_post_{i}")
    b.box("canopy_roof", "canopy_post_0", -8.6, 8.6, 5.1, 5.45, -4.2, 4.6, WHITE, 0.38, 0.18, "made:CanopyRoof#canopy_roof")
    b.box("podium", "stage_deck", -0.7, 0.7, 1.12, 2.25, 3.3, 4.3, TIMBER, 0.5, 0.08, "made:Podium#podium")
    b.box("podium_mic", "podium", -0.08, 0.08, 2.25, 2.85, 4.05, 4.2, STEEL, 0.3, 0.75, "made:Microphone#podium_mic")
    b.box("speaker_l", "stage_deck", -8.2, -7.2, 1.12, 2.5, 2.4, 3.3, [0.08, 0.08, 0.09, 1.0], 0.55, 0.2, "made:Loudspeaker#speaker_l")
    b.box("speaker_r", "stage_deck", 7.2, 8.2, 1.12, 2.5, 2.4, 3.3, [0.08, 0.08, 0.09, 1.0], 0.55, 0.2, "made:Loudspeaker#speaker_r")
    b.box("banner", "backdrop", -3.2, 3.2, 3.2, 4.8, -4.12, -3.9, [0.72, 0.32, 0.16, 1.0], 0.55, 0.04, "made:Banner#banner")
    b.box("door_leaf_l", "stage_deck", -4.3, -2.5, 1.12, 2.5, 5.15, 5.4, TIMBER, 0.5, 0.08, "made:EntryDoor#door_leaf_l")
    b.box("door_leaf_r", "stage_deck", 2.5, 4.3, 1.12, 2.5, 5.15, 5.4, TIMBER, 0.5, 0.08, "made:EntryDoor#door_leaf_r")
    b.add("sun_louvre_0", "canopy_roof", yaw_sections(0, 4.8, 3.2, 0.08, 4.55, 4.75, 0.15), WHITE, 0.35, 0.25, "made:SunLouvre#sun_louvre_0")
    b.box("story_plaque", "foundation_plinth", -1.1, 1.1, 0.2, 0.85, 9.4, 9.9, BRONZE, 0.4, 0.58, "made:StoryPlaque#story_plaque")


SPECS = [
    {
        "slug": "canberra-parliament-house",
        "title": "Canberra Parliament House",
        "reading": "REQ-CIVICS-001 government civic public institution. The flagmast and Great Verandah are parliamentary fabric, distinct from people-led civics.",
        "opened": 1988,
        "mass": 48000000.0,
        "lat": -35.308,
        "lon": 149.124,
        "elev": 590.0,
        "tint": (0.55, 0.58, 0.48),
        "seed": 198805,
        "freq": (96.0, 192.0),
        "area": 4200.0,
        "storeys": 2,
        "builder": build_parliament,
        "clips": ("entry_portal_doors_open_close", "flagmast_breeze_sway", "ventilation_or_sun_louvre_track"),
        "joints": [
            ("joint_foundation_plinth", None, (0.04, 0.04, -0.04, 0.04), 0, 8.0, 20000000, (0.0, 0.0, 0.0)),
            ("joint_structural_shell", 0, (0.05, 0.05, -0.05, 0.05), 0, 12.0, 8000000, (0.0, 6.0, 0.0)),
            ("joint_entry_door_l", 1, (0.15, 0.15, -1.45, 0.04), 1, 2.8, 80, (-1.2, 2.0, 33.8)),
            ("joint_entry_door_r", 1, (0.15, 0.15, -0.04, 1.45), 1, 2.8, 80, (1.2, 2.0, 33.8)),
            ("joint_flagmast", 1, (0.2, 0.35, -0.2, 0.2), 1, 42.0, 12000, (0.0, 40.0, 0.0)),
            ("joint_flag_cloth", 4, (0.55, 0.8, -0.4, 0.4), 1, 12.0, 18, (8.0, 72.0, 0.6)),
            ("joint_sun_louvre", 1, (0.4, 0.4, -0.6, 0.6), 1, 1.6, 40, (0.0, 5.5, 36.2)),
            ("joint_story_plaque", 0, (0.05, 0.05, -0.05, 0.05), 0, 0.6, 30, (0.0, 1.1, 66.4)),
        ],
    },
    {
        "slug": "canberra-old-parliament-house",
        "title": "Canberra Old Parliament House",
        "reading": "REQ-CIVICS-001 government civic public institution. The 1927 stripped classical house is a public institution, not people-led civics.",
        "opened": 1927,
        "mass": 22000000.0,
        "lat": -35.302,
        "lon": 149.130,
        "elev": 571.0,
        "tint": (0.88, 0.86, 0.80),
        "seed": 192705,
        "freq": (180.0, 360.0),
        "area": 2100.0,
        "storeys": 3,
        "builder": build_old_parliament,
        "clips": ("entry_portal_doors_open_close", "ventilation_or_sun_louvre_track", "flagmast_breeze_sway"),
        "joints": [
            ("joint_foundation_plinth", None, (0.04, 0.04, -0.04, 0.04), 0, 6.0, 9000000, (0.0, 0.0, 0.0)),
            ("joint_structural_shell", 0, (0.04, 0.04, -0.04, 0.04), 0, 10.0, 6000000, (0.0, 6.0, 0.0)),
            ("joint_entry_door_l", 1, (0.15, 0.15, -1.4, 0.05), 1, 2.6, 60, (-0.9, 2.8, 10.3)),
            ("joint_entry_door_r", 1, (0.15, 0.15, -0.05, 1.4), 1, 2.6, 60, (0.9, 2.8, 10.3)),
            ("joint_flagpole", 1, (0.25, 0.4, -0.25, 0.25), 1, 6.0, 80, (0.0, 16.0, 0.0)),
            ("joint_sun_louvre", 1, (0.35, 0.35, -0.5, 0.5), 1, 2.0, 25, (18.0, 8.7, 11.1)),
            ("joint_story_plaque", 0, (0.05, 0.05, -0.05, 0.05), 0, 0.5, 20, (0.0, 1.8, 16.4)),
        ],
    },
    {
        "slug": "aboriginal-tent-embassy-precinct",
        "title": "Aboriginal Tent Embassy Precinct",
        "reading": "REQ-CIVICS-001 people-led practice under First Nations custodianship. Human rights, human dignity, and self-determination. This precinct is not a government civic chamber.",
        "opened": 1972,
        "mass": 18000.0,
        "lat": -35.301,
        "lon": 149.130,
        "elev": 570.0,
        "tint": (0.62, 0.46, 0.30),
        "seed": 197201,
        "freq": (78.0, 146.0),
        "area": 480.0,
        "storeys": 1,
        "builder": build_embassy,
        "clips": ("entry_portal_doors_open_close", "hearth_ember_glow", "ventilation_or_sun_louvre_track"),
        "joints": [
            ("joint_foundation_plinth", None, (0.04, 0.04, -0.04, 0.04), 0, 3.0, 8000, (0.0, 0.0, 0.0)),
            ("joint_shelter_flap", 0, (0.3, 0.3, -1.2, 0.1), 1, 1.8, 12, (0.0, 1.2, 3.2)),
            ("joint_entry_door_l", 0, (0.25, 0.25, -1.2, 0.08), 1, 1.6, 8, (-6.2, 1.2, 0.5)),
            ("joint_entry_door_r", 0, (0.25, 0.25, -0.08, 1.2), 1, 1.6, 8, (6.2, 1.2, 0.5)),
            ("joint_flagpole", 0, (0.3, 0.45, -0.3, 0.3), 1, 6.0, 25, (-3.2, 4.0, 4.4)),
            ("joint_hearth", 0, (0.08, 0.08, -0.08, 0.08), 0, 0.5, 40, (0.0, 0.6, -4.6)),
            ("joint_story_plaque", 0, (0.05, 0.05, -0.05, 0.05), 0, 0.4, 15, (0.0, 0.4, 8.4)),
        ],
    },
    {
        "slug": "reconciliation-place-promenade-canberra",
        "title": "Reconciliation Place Promenade Canberra",
        "reading": "REQ-CIVICS-001 people-led reconciliation practice on a public promenade. Story capsules name the active reading. Distinct from the parliamentary government civic buildings.",
        "opened": 2002,
        "mass": 2400000.0,
        "lat": -35.300,
        "lon": 149.133,
        "elev": 572.0,
        "tint": (0.75, 0.74, 0.72),
        "seed": 200207,
        "freq": (154.0, 308.0),
        "area": 1600.0,
        "storeys": 1,
        "builder": build_reconciliation,
        "clips": ("entry_portal_doors_open_close", "sliver_wind_sway", "ventilation_or_sun_louvre_track"),
        "joints": [
            ("joint_foundation_plinth", None, (0.04, 0.04, -0.04, 0.04), 0, 4.0, 900000, (0.0, 0.0, 0.0)),
            ("joint_structural_shell", 0, (0.08, 0.2, -0.15, 0.15), 1, 8.0, 4000, (0.0, 5.0, 0.0)),
            ("joint_entry_door_l", 0, (0.15, 0.15, -1.3, 0.05), 1, 1.5, 30, (-1.2, 1.0, 6.5)),
            ("joint_entry_door_r", 0, (0.15, 0.15, -0.05, 1.3), 1, 1.5, 30, (1.2, 1.0, 6.5)),
            ("joint_sliver_array", 1, (0.25, 0.45, -0.2, 0.2), 1, 9.0, 1800, (0.0, 6.0, 0.0)),
            ("joint_sun_louvre", 0, (0.3, 0.3, -0.5, 0.5), 1, 1.4, 20, (-8.0, 1.3, 5.2)),
            ("joint_story_plaque", 0, (0.05, 0.05, -0.05, 0.05), 0, 0.5, 40, (0.0, 0.7, -6.4)),
        ],
    },
    {
        "slug": "federation-mall-civics-stage-canberra",
        "title": "Federation Mall Civics Stage Canberra",
        "reading": "REQ-CIVICS-001 people-led civics assembly stage. Not a government chamber. The podium is for public gatherings under custodianship.",
        "opened": 2013,
        "mass": 85000.0,
        "lat": -35.299,
        "lon": 149.131,
        "elev": 568.0,
        "tint": (0.72, 0.62, 0.48),
        "seed": 201307,
        "freq": (198.0, 396.0),
        "area": 520.0,
        "storeys": 1,
        "builder": build_federation,
        "clips": ("entry_portal_doors_open_close", "ventilation_or_sun_louvre_track", "podium_address_idle"),
        "joints": [
            ("joint_foundation_plinth", None, (0.04, 0.04, -0.04, 0.04), 0, 3.0, 40000, (0.0, 0.0, 0.0)),
            ("joint_canopy", 0, (0.12, 0.2, -0.12, 0.12), 1, 4.0, 2500, (0.0, 5.2, 0.0)),
            ("joint_entry_door_l", 0, (0.2, 0.2, -1.35, 0.05), 1, 1.4, 22, (-3.4, 1.8, 5.3)),
            ("joint_entry_door_r", 0, (0.2, 0.2, -0.05, 1.35), 1, 1.4, 22, (3.4, 1.8, 5.3)),
            ("joint_podium", 0, (0.08, 0.08, -0.08, 0.08), 0, 1.1, 40, (0.0, 1.7, 3.8)),
            ("joint_sun_louvre", 1, (0.35, 0.35, -0.4, 0.4), 1, 3.0, 30, (0.0, 4.6, 4.8)),
            ("joint_story_plaque", 0, (0.05, 0.05, -0.05, 0.05), 0, 0.4, 18, (0.0, 0.5, 9.6)),
        ],
    },
]


def _split_brackets(text: str, open_ch: str, close_ch: str) -> list[str]:
    """Top-level bracket groups inside a bracketed array, including their brackets."""
    if not text:
        return []
    depth = 0
    start = None
    groups: list[str] = []
    in_str = False
    esc = False
    for i, ch in enumerate(text):
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch == open_ch:
            if depth == 1:
                start = i
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 1 and start is not None:
                groups.append(text[start : i + 1])
                start = None
    return groups


def _fmt_rings(rings: list[list[tuple[float, float, float]]]) -> str:
    chunks = []
    for ring in rings:
        pts = ",".join(f"[{p[0]:.4f},{p[1]:.4f},{p[2]:.4f}]" for p in ring)
        chunks.append("[" + pts + "]")
    return "[" + ",".join(chunks) + "]"


def _aabb_tuple(pts: list[tuple[float, float, float]]) -> tuple[float, float, float, float, float, float]:
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    zs = [p[2] for p in pts]
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


def _gap_axes(
    a: tuple[float, float, float, float, float, float],
    b: tuple[float, float, float, float, float, float],
) -> tuple[float, float, float]:
    return (
        max(0.0, a[0] - b[1], b[0] - a[1]),
        max(0.0, a[2] - b[3], b[2] - a[3]),
        max(0.0, a[4] - b[5], b[4] - a[5]),
    )


def _closest_pair(
    child: list[tuple[float, float, float]],
    parent: list[tuple[float, float, float]],
) -> tuple[float, tuple[float, float, float], tuple[float, float, float]]:
    best = float("inf")
    bp = child[0]
    bq = parent[0]
    step_c = max(1, len(child) // 80)
    step_p = max(1, len(parent) // 80)
    for i in range(0, len(child), step_c):
        cx, cy, cz = child[i]
        for j in range(0, len(parent), step_p):
            px, py, pz = parent[j]
            d = (cx - px) ** 2 + (cy - py) ** 2 + (cz - pz) ** 2
            if d < best:
                best = d
                bp = child[i]
                bq = parent[j]
    # Refine around the coarse hit so the weld lands on real vertices.
    cx, cy, cz = bp
    for px, py, pz in parent:
        d = (cx - px) ** 2 + (cy - py) ** 2 + (cz - pz) ** 2
        if d < best:
            best = d
            bq = (px, py, pz)
    px, py, pz = bq
    for qx, qy, qz in child:
        d = (qx - px) ** 2 + (qy - py) ** 2 + (qz - pz) ** 2
        if d < best:
            best = d
            bp = (qx, qy, qz)
    return math.sqrt(best) if best < float("inf") else 1e9, bp, bq


def _socket_extend(
    rings: list[list[tuple[float, float, float]]],
    parent_box: tuple[float, float, float, float, float, float],
    penetration: float = 0.012,
) -> list[list[tuple[float, float, float]]]:
    """Pull the near face of a loft into its parent box by penetration metres."""
    flat = [p for ring in rings for p in ring]
    box = _aabb_tuple(flat)
    dx, dy, dz = _gap_axes(box, parent_box)
    if dx <= 1e-6 and dy <= 1e-6 and dz <= 1e-6:
        return rings
    span = max(box[1] - box[0], box[3] - box[2], box[5] - box[4], 1e-3)
    tol = max(0.05, min(0.45, span * 0.1))
    moves: list[tuple[int, float, float]] = []
    # (axis index, child-low, delta to apply to the near extreme)
    if dx > 1e-6:
        if box[0] > parent_box[1]:
            moves.append((0, 0, (parent_box[1] - penetration) - box[0]))
        else:
            moves.append((0, 1, (parent_box[0] + penetration) - box[1]))
    if dy > 1e-6:
        if box[2] > parent_box[3]:
            moves.append((1, 0, (parent_box[3] - penetration) - box[2]))
        else:
            moves.append((1, 1, (parent_box[2] + penetration) - box[3]))
    if dz > 1e-6:
        if box[4] > parent_box[5]:
            moves.append((2, 0, (parent_box[5] - penetration) - box[4]))
        else:
            moves.append((2, 1, (parent_box[4] + penetration) - box[5]))
    out: list[list[tuple[float, float, float]]] = []
    for ring in rings:
        nxt = []
        for p in ring:
            x, y, z = p
            coords = [x, y, z]
            for axis, high, delta in moves:
                extreme = box[axis * 2 + (1 if high else 0)]
                if abs(coords[axis] - extreme) <= tol:
                    coords[axis] = coords[axis] + delta
            coords[1] = max(0.0, coords[1])
            nxt.append((coords[0], coords[1], coords[2]))
        out.append(nxt)
    return out


def _weld_ring(pt: tuple[float, float, float], radius: float = 0.008) -> list[tuple[float, float, float]]:
    ring = [pt]
    for i in range(1, 8):
        ang = math.tau * i / 8.0
        ring.append((
            pt[0] + radius * math.cos(ang),
            pt[1] + radius * 0.35 * math.sin(ang),
            pt[2] + radius * math.sin(ang),
        ))
    return ring


def _weld_sections(p_child: tuple[float, float, float], p_parent: tuple[float, float, float]) -> list[list[tuple[float, float, float]]]:
    mid = tuple((a + b) * 0.5 for a, b in zip(p_child, p_parent))
    return [_weld_ring(p_parent), _weld_ring(mid), _weld_ring(p_child)]


def repair_pass4_vibe(text: str) -> str:
    """Parent along real overlaps, socket air gaps <= contact, weld residual vertices.

    Verifier contiguity is vertex-to-vertex, so a slab and the column standing on
    it can share a face and still fail. Socket welds are 8 mm tubes whose end
    vertices are copies of an existing parent vertex and child vertex.
    """
    import verify_pass3_polish as polish

    invokes = polish.scan_invokes(text)
    assemblies = [
        (var, block, polish.parse_parts(block))
        for var, morph, block in invokes
        if morph == "hypermedia.manifold.sweep_assembly_profile"
    ]
    assemblies = [item for item in assemblies if item[2]]
    if not assemblies:
        return text
    _avar, assembly_block, parts = assemblies[0]
    clouds: dict[str, list[list[tuple[float, float, float]]]] = {}
    flat: dict[str, list[tuple[float, float, float]]] = {}
    loft_blocks: dict[str, str] = {}
    for var, morph, block in invokes:
        if morph != "hypermedia.manifold.loft":
            continue
        section = polish.keyed_array(block, "sections")
        rings = []
        for group in _split_brackets(section, "[", "]"):
            pts = [(float(a), float(b), float(c)) for a, b, c in polish.TRIPLE_RE.findall(group)]
            if pts:
                rings.append(pts)
        if not rings:
            continue
        clouds[var] = rings
        flat[var] = [p for ring in rings for p in ring]
        loft_blocks[var] = block

    keys = []
    orig_parent: dict[str, str | None] = {}
    mesh_of: dict[str, str] = {}
    for key, parent, mesh in parts:
        keys.append(key)
        orig_parent[key] = parent
        mesh_of[key] = mesh
    present = [k for k in keys if mesh_of.get(k) in flat and flat[mesh_of[k]]]
    if not present:
        return text

    parent_of: dict[str, str | None] = dict(orig_parent)
    tol = 0.010

    def box_of(key: str) -> tuple[float, float, float, float, float, float]:
        return _aabb_tuple(flat[mesh_of[key]])

    def gap(a: str, b: str) -> float:
        dx, dy, dz = _gap_axes(box_of(a), box_of(b))
        return math.sqrt(dx * dx + dy * dy + dz * dz)

    def overlaps(a: str, b: str) -> bool:
        return gap(a, b) <= tol

    def assign_tree() -> set[str]:
        roots = [k for k in present if not parent_of.get(k)]
        if not roots:
            roots = [present[0]]
            parent_of[present[0]] = None
        adj: dict[str, list[str]] = {k: [] for k in present}
        for i, a in enumerate(present):
            for b in present[i + 1 :]:
                if overlaps(a, b):
                    adj[a].append(b)
                    adj[b].append(a)
        seen: set[str] = set(roots)
        order = list(roots)
        tree_parent: dict[str, str | None] = {r: None for r in roots}
        cursor = 0
        while cursor < len(order):
            cur = order[cursor]
            cursor += 1
            for nxt in adj[cur]:
                if nxt in seen:
                    continue
                seen.add(nxt)
                tree_parent[nxt] = cur
                order.append(nxt)

        def cycles(key: str, new_parent: str | None) -> bool:
            cur = new_parent
            guard = 0
            while cur:
                if cur == key:
                    return True
                cur = parent_of.get(cur)
                guard += 1
                if guard > len(present) + 2:
                    return True
            return False

        for key in order:
            if key in roots:
                parent_of[key] = None
                continue
            orig = orig_parent.get(key)
            if orig in seen and orig in adj[key] and not cycles(key, orig):
                parent_of[key] = orig
            else:
                parent_of[key] = tree_parent.get(key)
        return seen

    reached = assign_tree()
    # Socket parts that still sit in the air onto the nearest reached member.
    for _ in range(12):
        missing = [k for k in present if k not in reached]
        if not missing:
            break
        best: tuple[float, str, str] | None = None
        for key in missing:
            for host in reached:
                g = gap(key, host)
                if best is None or g < best[0]:
                    best = (g, key, host)
        if best is None:
            break
        _g, key, host = best
        mesh = mesh_of[key]
        rings = clouds[mesh]
        for _try in range(4):
            rings = _socket_extend(rings, box_of(host))
            clouds[mesh] = rings
            flat[mesh] = [p for ring in rings for p in ring]
            if overlaps(key, host):
                break
        parent_of[key] = host
        reached = assign_tree()
        reached.add(key)

    # Weld any parent/child pair whose sample vertices are still > 8 mm apart.
    welds: list[tuple[str, str, list[list[tuple[float, float, float]]], str]] = []
    for key in present:
        host = parent_of.get(key)
        if not host or host not in flat or mesh_of.get(host) not in flat:
            continue
        dist, child_pt, parent_pt = _closest_pair(flat[mesh_of[key]], flat[mesh_of[host]])
        if dist <= 0.008:
            continue
        weld_key = f"socket_weld_{len(welds):03d}"
        welds.append((weld_key, host, _weld_sections(child_pt, parent_pt), key))
        parent_of[key] = weld_key

    if not welds and all(parent_of.get(k) == orig_parent.get(k) for k in present):
        # Still rewrite loft rings if extension mutated them before a later assign
        # put the parent back. Compare ring text below only when mutated.
        pass

    mutated = []
    for key in present:
        mesh = mesh_of[key]
        block = loft_blocks.get(mesh)
        if not block:
            continue
        old_sec = polish.keyed_array(block, "sections")
        new_sec = _fmt_rings(clouds[mesh])
        if old_sec != new_sec:
            mutated.append((mesh, old_sec, new_sec))

    for mesh, old_sec, new_sec in mutated:
        needle = f'let {mesh} = capability.invoke("hypermedia.manifold.loft", '
        idx = text.find(needle)
        if idx < 0:
            continue
        brace = text.find("{", idx)
        block = polish.brace_block(text, brace)
        if not block or old_sec not in block:
            continue
        new_block = block.replace(old_sec, new_sec, 1)
        text = text[:brace] + new_block + text[brace + len(block) :]

    for key in present:
        new_parent = parent_of.get(key)
        old_parent = orig_parent.get(key)
        if new_parent == old_parent:
            continue
        match = re.search(rf'\{{key:"{re.escape(key)}"(?:,parent:"[^"]*")?', text)
        if not match:
            continue
        if new_parent:
            repl = '{key:"%s",parent:"%s"' % (key, new_parent)
        else:
            repl = '{key:"%s"' % key
        text = text[: match.start()] + repl + text[match.end() :]

    if welds:
        loft_lines = []
        part_bits = []
        for weld_key, host, rings, _child in welds:
            color = "[0.450,0.450,0.430,1]"
            match = re.search(rf'key:"{re.escape(host)}"[^}}]*color:\[([^\]]+)\]', text)
            if match:
                color = "[" + match.group(1) + "]"
            loft_lines.append(
                f'let m_{weld_key} = capability.invoke("hypermedia.manifold.loft", '
                f'{{sections:{_fmt_rings(rings)},interpolation:"cubic",samples:2,caps:true}});'
            )
            part_bits.append(
                "{key:\"%s\",parent:\"%s\",mesh:m_%s,semantic_id:\"made:StructuralSocket#%s\","
                "color:%s,roughness:0.55,metallic:0.08,shading:\"smooth\"}"
                % (weld_key, host, weld_key, weld_key, color)
            )
        marker = 'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile"'
        at = text.find(marker)
        if at < 0:
            return text
        text = text[:at] + "\n".join(loft_lines) + "\n" + text[at:]
        at = text.find(marker)
        brace = text.find("{", at)
        block = polish.brace_block(text, brace)
        if not block:
            return text
        parts_arr = polish.keyed_array(block, "parts")
        if not parts_arr:
            return text
        inserted = parts_arr[:-1] + "," + ",".join(part_bits) + parts_arr[-1]
        new_block = block.replace(parts_arr, inserted, 1)
        text = text[:brace] + new_block + text[brace + len(block) :]
        print(f"pass4 welds: {len(welds)}", flush=True)
    return text


def vibe_for(spec: dict, b: Build) -> str:
    slug = spec["slug"]
    iri = f"https://qualia.poiesis.org/entities/{slug}"
    lines = [
        f"// {spec['title']} — TW-04 standalone manufactured landmark.",
        "// +Y up, +Z forward, plinth contact y=0. DOM-AX-1: no organism mesh and no natural terrain.",
        "// AREF only: poiesis:hasPlantingSocket poiesis:hasStockingSocket",
        f"// {spec['reading']}",
        'requires [capability("capability.invoke")];',
        f'let enterable_portals = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {{footprint_area_m2: {spec["area"]:.1f}, storeys: {int(spec["storeys"])}, window_wall_ratio: 0.32}});',
    ]
    for part in b.parts:
        secs = ",".join("[" + ",".join(fmt_pt(p) for p in sec) + "]" for sec in part["sections"])
        lines.append(
            f'let m_{part["key"]} = capability.invoke("hypermedia.manifold.loft", {{sections:[{secs}],interpolation:"cubic",samples:2,caps:true}});'
        )
    part_lits = []
    for part in b.parts:
        parent = f'parent:"{part["parent"]}",' if part["parent"] else ""
        col = ",".join(f"{c:.3f}" for c in part["color"])
        part_lits.append(
            f'{{key:"{part["key"]}",{parent}mesh:m_{part["key"]},semantic_id:"{part["semantic"]}",color:[{col}],roughness:{part["rough"]:.2f},metallic:{part["metal"]:.2f},shading:"smooth"}}'
        )
    lines.append(
        f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{spec["title"]}",parts:[{",".join(part_lits)}]}});'
    )
    tr, tg, tb = spec["tint"]
    f1, f2 = spec["freq"]
    joint_lits = []
    bind_lits = []
    for joint in spec["joints"]:
        name, parent, swing, regime, length, mass, pos = joint
        parent_s = "" if parent is None else f", parent: {int(parent)}"
        sw = ",".join(f"{v:.4f}" for v in swing)
        joint_lits.append(
            f'{{ iri: "{iri}#{name}"{parent_s}, swing_twist_rad: [{sw}], solver_regime: {int(regime)}, bone_length_m: {length:.3f}, segment_mass_kg: {mass:.1f}, epistemic_tier: 1, confidence_q8: 232 }}'
        )
        bind_lits.append(
            f'{{ iri: "{iri}#{name}", world_position_m: [{pos[0]:.3f}, {pos[1]:.3f}, {pos[2]:.3f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }}'
        )
    height = max(1.0, b.bounds.mx[1] - min(0.0, b.bounds.mn[1]))
    mass = spec["mass"]
    clips = spec["clips"]
    afford = [
        ("trigger_portal_enter_foyer", "joint_entry_door_l", "PortalEnterFoyer", "physical"),
        ("trigger_story_capsule_anchor", "joint_story_plaque", "StoryCapsuleAnchor", "sensing"),
        ("trigger_dusk_architectural_lighting", "joint_foundation_plinth", "DuskArchitecturalLighting", "sensing"),
        ("trigger_steward_charter_inspect", "joint_structural_shell" if any(j[0] == "joint_structural_shell" for j in spec["joints"]) else "joint_foundation_plinth", "StewardCharterInspect", "sensing"),
    ]
    aff_lits = []
    for action, joint, cap, cat in afford:
        aff_lits.append(
            f'{{ action_iri: "{iri}#{action}", anchor_joint_iri: "{iri}#{joint}", capability_iri: "https://qualia.poiesis.org/ontology#{cap}", topic_iri: "https://qualia.poiesis.org/topic/{action}", category: "{cat}" }}'
        )
    length_m = (b.bounds.mx[2] - b.bounds.mn[2]) * 1.4 + 2.0
    width_m = (b.bounds.mx[0] - b.bounds.mn[0]) * 1.4 + 2.0
    height_env = b.bounds.mx[1] * 1.4 + 2.0
    us = slug.replace("-", "_")
    lines.append(f"""
let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: assembly.mesh, mode: "decimate", target_triangles: 5200, max_error: 0.08}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{mesh: frame_mesh, iterations: 4}});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{mesh: frame_mesh, uvs: unwrapped.uvs}});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{side: 512, seed: {spec["seed"]}, tint: [{tr:.3f},{tg:.3f},{tb:.3f}], contrast: 0.28, relief: 0.004, bands: [10, 3], band_strength: 0.32, roughness: 0.55, metallic: 0.08}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{closure: "principled_v2", base_color: [{tr:.3f},{tg:.3f},{tb:.3f}], roughness: 0.5, metallic: 0.08, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json, colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm, albedo: surface_maps.colour, entity_iri: "{iri}", topology: true, spatial_index: true}});
let cdag = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {{source_10d: pbr_base, bake_octahedral_impostor: false}});
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{source: pbr_base, joints: [{",".join(joint_lits)}]}});
let rig_binds = [{",".join(bind_lits)}];
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope", falloff_m: 6.0, actor_group_iri: "{iri}#joint_foundation_plinth", context_iri: "{iri}"}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope", falloff_m: 6.0, actor_group_iri: "{iri}#joint_foundation_plinth", context_iri: "{iri}", morph_targets: [{{iri: "{iri}#morph_NightWindowWarmGlow", deltas: [{{vertex: 0, position_m: [0.0, 0.02, 0.0]}}, {{vertex: 1, position_m: [0.0, 0.015, 0.01]}}]}}, {{iri: "{iri}#morph_service_louvre_flex", deltas: [{{vertex: 2, position_m: [0.0, 0.01, 0.02]}}]}}]}});
let pheno_calm = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: {mass * 0.98:.1f}, rest_height_m: {height:.2f}, pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.01, initial_spring_velocity_m_s: 0.0}});
let pheno_gust = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: {mass * 1.02:.1f}, rest_height_m: {height:.2f}, pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.012, initial_spring_velocity_m_s: 0.0}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{source: skl2.container_10d, taxon_iri: "{iri}", envelope: {{length_m: [1.0, {length_m:.3f}], width_m: [1.0, {width_m:.3f}], height_m: [0.5, {height_env:.3f}], mass_kg: [{mass * 0.4:.1f}, {mass * 2.2:.1f}]}}, frame_mass_kg: {mass:.1f}, phenotypes: [{{mesh: base_skin.mesh, mass_kg: {mass:.1f}}}, {{mesh: pheno_calm.mesh, mass_kg: {mass * 0.98:.1f}}}, {{mesh: pheno_gust.mesh, mass_kg: {mass * 1.02:.1f}}}], mode_count: 2, affordances: [{",".join(aff_lits)}], developmental_keyframes: [{{age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0}}, {{age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 0.99}}, {{age_days: 10950.0, stage: 3, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 0.97}}]}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{source: base_skin.mesh, geometry_iri: "{iri}#gtop", metric_regime: "Euclidean", graphs: [{{graph_iri: "{iri}#socket_entry_threshold_socket_story_plaque_hasPlantingSocket_hasStockingSocket", role: "SemanticOverlay", morphology: "DirectedMultigraph", anchors: [{{domain: "Vertex", cell_index: 0}}, {{domain: "Vertex", cell_index: 1}}, {{domain: "Vertex", cell_index: 2}}, {{domain: "Vertex", cell_index: 3}}], edges: []}}]}});
let clip_doors = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[0.0,1.15,0.0]}}], fps:24, duration:1.4, easing:"ease_in_out", property:"rotation"}});
let clip_sway = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:0.5,value:[0.0,0.0,0.18]}},{{time:1.0,value:[0.0,0.0,-0.12]}}], fps:24, duration:2.4, easing:"ease_in_out", property:"rotation"}});
let clip_louvre = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.35,0.0,0.0]}},{{time:1.0,value:[-0.2,0.0,0.0]}}], fps:24, duration:3.0, easing:"smoothstep", property:"rotation"}});
let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {{strips: [{{name:"{clips[0]}", start_time:0.0, end_time:1.4, weight:1.0, blend_mode:"replace", start_val:[0.0,0.0,0.0], end_val:[0.0,1.15,0.0], transition:"cubic"}}, {{name:"{clips[1]}", start_time:0.0, end_time:2.4, weight:0.85, blend_mode:"add", start_val:[0.0,0.0,-0.12], end_val:[0.0,0.0,0.18], transition:"sine"}}, {{name:"{clips[2]}", start_time:0.0, end_time:3.0, weight:0.7, blend_mode:"add", start_val:[0.35,0.0,0.0], end_val:[-0.2,0.0,0.0], transition:"sine"}}], eval_time: 0.8}});
let ik_door = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {{root: [0.0, 0.2, 0.0], target: [0.8, 1.4, 1.2], pole: [0.0, 1.0, 0.0], upper_length: 1.1, lower_length: 0.9}});
let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{bodies: [{{id: "plinth", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 1.0, inv_mass: 0.0}}, {{id: "door_l", position: [-1.0, 1.6, 2.0], velocity: [0.0, 0.0, 0.02], radius: 0.4, inv_mass: 0.02}}], area_override: {{bounds_min: [-180.0, -4.0, -180.0], bounds_max: [180.0, 120.0, 180.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.25, wind: [1.2, 0.0, 0.4]}}, dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0}});
let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {{prev_position: [0.0, 1.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0], curr_position: [0.02, 1.0, 0.0], curr_rotation: [0.0, 0.1305, 0.0, 0.9914], alpha: 0.5, teleport: false}});
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: frame_mesh, mode: "decimate", target_triangles: 1800, max_error: 0.16}});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: frame_mesh, mode: "decimate", target_triangles: 640, max_error: 0.32}});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true}});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true}});
let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{origin_lat_lon: [{spec["lat"]:.3f}, {spec["lon"]:.3f}], base_elevation_m: {spec["elev"]:.1f}, grid_side: 16, record_mode: "strata", strokes: [{{op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.18, falloff: "gaussian"}}]}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{origin: [-4.0, 0.0, -4.0], voxel_size: 1.5, grid_dims: [4, 4, 4], epoch_s: 1732060800.0, sources: [{{position: [0.0, 2.0, 1.0], e_amplitude: [4.0, 6.0, 3.5], wavelength_nm: 590.0, phase: 0.0, stokes: [0.1, 0.02, 0.0]}}], dipoles: [{{position: [0.0, 1.2, 0.0], dipole_moment: [0.02, 0.04, 0.01], carrier_hz: 900000000.0, potential_v: 24.0, label: "architectural_lighting_bus"}}], constitutive: {{epsilon_r: 6.0, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "made_world_civic_landmark", label: "{slug} field"}}}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{emf: field_emf, axis: "y", slice_index: 1, width: 256, height: 256, exposure: 1.15}});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{image: spectral_slice}});
let tone_a = capability.invoke("hypermedia.acoustics.synthesize_tone", {{frequency: {f1:.1f}, sample_rate: 48000, frames: 24000, amplitude: 0.28}});
let tone_af = capability.invoke("hypermedia.acoustics.filter_biquad", {{audio: tone_a, mode: "lowpass", cutoff_hz: {f1 * 4:.1f}, q: 0.7, gain_db: 0.0}});
let tone_b = capability.invoke("hypermedia.acoustics.synthesize_tone", {{frequency: {f2:.1f}, sample_rate: 48000, frames: 24000, amplitude: 0.16}});
let tone_bf = capability.invoke("hypermedia.acoustics.filter_biquad", {{audio: tone_b, mode: "bandpass", cutoff_hz: {f2:.1f}, q: 1.4, gain_db: 0.4}});
let cue_mix = capability.invoke("hypermedia.acoustics.mix_tracks", {{tracks: [{{audio: tone_af, gain: 0.75, offset_seconds: 0.0, fade_in_seconds: 0.05, fade_out_seconds: 0.14}}, {{audio: tone_bf, gain: 0.45, offset_seconds: 0.03, fade_in_seconds: 0.06, fade_out_seconds: 0.12}}], master_gain: 0.8}});
let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{audio: cue_mix, bitrate: 96000, format: "qac", species_id: "urn:qualia:artefact:{us}", cue_profile: "architectural_ambience_v1"}});
let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {{op: "compile_vibe_bytecode", parameters: {{source: "actuation.vibe"}}}});
let mut asset = {{ files: [
    {{key: "{slug}.10d", resource: assembly.container_10d}},
    {{key: "{slug}-pbr.10d", resource: eont_10d.container_10d}},
    {{key: "lods/lod0.10d", resource: skinned.container_10d}},
    {{key: "lods/lod1.10d", resource: lod1_10d}},
    {{key: "lods/lod2.10d", resource: lod2_10d}},
    {{key: "{slug}-gtop.q42", resource: gtop_res.gtop}},
    {{key: "{slug}-material.m64", resource: material_m64}},
    {{key: "{slug}-field.emf", resource: field_emf}},
    {{key: "{slug}-cue.qac", resource: cue_qac}},
    {{key: "actuation.vbc", resource: vbc}},
    {{key: "surface-albedo.png", resource: surface_pbr_set.colour}},
    {{key: "surface-normal.png", resource: surface_pbr_set.normal}},
    {{key: "surface-orm.png", resource: surface_pbr_set.orm}},
    {{key: "spectral-slice.png", resource: spectral_slice_png}},
    {{key: "turnaround.png", resource: assembly.turntable_png}},
    {{key: "blueprint.svg", resource: assembly.blueprint_svg}}
] }};
""")
    return repair_pass4_vibe("\n".join(lines) + "\n")


def write_repo_texts(spec: dict, b: Build, repo: Path) -> None:
    slug = spec["slug"]
    iri = f"https://qualia.poiesis.org/entities/{slug}"
    (repo / "source").mkdir(parents=True, exist_ok=True)
    (repo / "ontology").mkdir(parents=True, exist_ok=True)
    (repo / "dossier").mkdir(parents=True, exist_ok=True)
    (repo / "previews").mkdir(parents=True, exist_ok=True)
    (repo / "source" / f"{slug}.vibe").write_text(vibe_for(spec, b), encoding="utf-8")
    (repo / "source" / "actuation.vibe").write_text(
        render_actuation_vibe(slug, "made_world", "prop_structure"), encoding="utf-8"
    )
    plenum = render_plenum_manifest(slug, "made_world", "prop_structure", spec["title"], mass_kg=spec["mass"], joint_count=len(spec["joints"]))
    mn, mx = b.bounds.mn, b.bounds.mx
    plenum["spatial_topology"]["aabb_min_m"] = [round(mn[0], 3), 0.0, round(mn[2], 3)]
    plenum["spatial_topology"]["aabb_max_m"] = [round(mx[0], 3), round(max(mx[1], 0.1), 3), round(mx[2], 3)]
    dx, dy, dz = mx[0] - mn[0], max(mx[1], 0.1), mx[2] - mn[2]
    plenum["spatial_topology"]["bounding_sphere_m"] = round(0.5 * math.sqrt(dx * dx + dy * dy + dz * dz), 3)
    plenum["kinematics_animation"]["state_graph"] = {
        "default_clip": spec["clips"][0],
        "clips": {name: {"duration_s": 2.0, "looping": True, "stride_m": 0.0} for name in spec["clips"]},
    }
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(spec["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": "trigger_portal_enter_foyer", "shape": "box", "radius_m": 6.0, "kind": "portal_enter"},
        {"id": "trigger_story_capsule_anchor", "shape": "sphere", "radius_m": 3.0, "kind": "story_capsule"},
        {"id": "trigger_dusk_architectural_lighting", "shape": "sphere", "radius_m": 40.0, "kind": "time_of_day"},
        {"id": "trigger_steward_charter_inspect", "shape": "sphere", "radius_m": 8.0, "kind": "charter_inspect"},
    ]
    plenum["physics_matter"]["dynamics"]["mass_kg"] = spec["mass"]
    plenum["physics_matter"]["dynamics"]["body_type"] = "static"
    (repo / "plenum-manifest.json").write_text(json.dumps(plenum, indent=2) + "\n", encoding="utf-8")
    (repo / "dossier" / "claims.json").write_text(json.dumps(render_claims(slug, PACKET), indent=2) + "\n", encoding="utf-8")
    (repo / "manifest.q42.yaml").write_text(render_manifest_yaml(slug, "made_world", spec["title"]), encoding="utf-8")
    (repo / "synth.project.json").write_text(json.dumps({
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "made_world",
        "fiction": False,
        "entity_iri": iri,
        "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
        "quality_profile": "production16",
        "work_packet": PACKET,
    }, indent=2) + "\n", encoding="utf-8")
    (repo / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n*.pyc\n", encoding="utf-8")
    (repo / "README.md").write_text(
        f"# {spec['title']}\n\n"
        f"Standalone manufactured landmark for Webizen packet TW-04. One model, one directory.\n\n"
        f"{spec['reading']}\n\n"
        f"Procedural architectural massing at public-landmark scale. Opened {spec['opened']}. "
        "Plinth contact is y = 0. Entry doors, louvres or flag cloth, and story plaques are separate loft parts on an SKL2 rig.\n\n"
        "DOM-AX-1: planting and stocking are AREF sockets only. No organism mesh and no natural terrain is baked here. "
        "The forecourt, where present, is abstract paving, not a copy of a copyrighted artwork.\n\n"
        "License: CC-BY-NC-ND-4.0. Moral rights stay with the author under UDHR Article 27(2) and ICESCR Article 15(1)(c). "
        "Custodianship is a Permissive Commons practice. Human review status is unreviewed and advisory.\n",
        encoding="utf-8",
    )
    (repo / "ontology" / "index.n3").write_text(
        f"""@prefix qualia: <https://qualiadb.org/ontology/> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{iri}> a poiesis:EngineeredArtefactTwin ;
    dct:title "{spec['title']}" ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    qualia:stratumL0 "plinth_contact_and_footing_strata_m64" ;
    qualia:stratumL1 "skl2_door_louvre_flag_joint_tree" ;
    qualia:stratumL2 "night_window_glow_and_louvre_mrp1" ;
    qualia:stratumL3 "stone_metal_glass_and_timber_bsdf" ;
    qualia:stratumL4 "public_foyer_hygiene_and_access" ;
    qualia:stratumL5 "custodianship_and_aref_socket_graph" ;
    qualia:stratumL6QuantumPhysics "principled_bsdf_photonic_pbr_and_architectural_emf_coupling" .
""",
        encoding="utf-8",
    )
    comps = "\n".join(
        f'    made:hasComponent "{part["key"]}" ;' for part in b.parts[:12]
    )
    (repo / "ontology" / "artefact.n3").write_text(
        f"""@prefix dct: <http://purl.org/dc/terms/> .
@prefix made: <urn:qualia:made:> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix charter: <https://qualia.poiesis.org/charter/> .

<{iri}> a made:Artefact ;
    dct:title "{spec['title']}" ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    made:lengthM "{max(1.0, b.bounds.mx[2] - b.bounds.mn[2]):.3f}"^^xsd:decimal ;
    made:widthM "{max(1.0, b.bounds.mx[0] - b.bounds.mn[0]):.3f}"^^xsd:decimal ;
    made:heightM "{max(1.0, b.bounds.mx[1]):.3f}"^^xsd:decimal ;
    made:curbMassKg "{spec['mass']:.1f}"^^xsd:decimal ;
    made:openedYear {spec['opened']} ;
    charter:activeReading "{spec['reading']}" ;
{comps}
    made:hasPort <{iri}#socket-entry-threshold> ;
    poiesis:hasPlantingSocket <{iri}#socket-planting-aref> ;
    poiesis:hasStockingSocket <{iri}#socket-stocking-aref> .

<{iri}#socket-entry-threshold> a made:WalkInPortal .
<{iri}#socket-planting-aref> a poiesis:PlantingSocket .
<{iri}#socket-stocking-aref> a poiesis:StockingSocket .
""",
        encoding="utf-8",
    )
    charter = render_custodianship_charter_n3(slug, "made_world", spec["title"])
    (repo / "ontology" / "custodianship-charter.n3").write_text(charter, encoding="utf-8")
    with (repo / "ontology" / "artefact.n3").open("a", encoding="utf-8") as handle:
        handle.write("\n" + charter)
    (repo / "ontology" / "shapes.shacl.ttl").write_text(
        f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix made: <urn:qualia:made:> .
@prefix design: <urn:qualia:design:{slug}:> .

design:ArtefactShape a sh:NodeShape ;
    sh:targetNode <{iri}> ;
    sh:property [ sh:path made:lengthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:widthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:heightM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:curbMassKg ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:hasComponent ; sh:minCount 3 ] ;
    sh:property [ sh:path made:hasPort ; sh:minCount 1 ] .
""",
        encoding="utf-8",
    )


def run_synth(args: list[str], log_path: Path) -> None:
    proc = subprocess.run([str(SYNTH), *args], capture_output=True, text=True, encoding="utf-8", errors="replace")
    log_path.write_text((proc.stdout or "") + "\n" + (proc.stderr or ""), encoding="utf-8")
    if proc.returncode != 0:
        tail = "\n".join((proc.stderr or proc.stdout or "").splitlines()[-40:])
        raise RuntimeError(f"synth {' '.join(args[:3])} failed ({proc.returncode})\n{tail}")


def install_one(spec: dict) -> None:
    slug = spec["slug"]
    repo = POIESIS / slug
    b = Build()
    spec["builder"](b)
    if b.bounds.mn[1] < -1e-6:
        raise SystemExit(f"{slug}: geometry dips below y=0 ({b.bounds.mn[1]})")
    repo.mkdir(parents=True, exist_ok=True)
    write_repo_texts(spec, b, repo)
    stamp = datetime.now().strftime("%Y%m%d%H%M%S")
    run = RUNS / f"tw04-{slug}-{stamp}"
    export = run / "export"
    run.mkdir(parents=True)
    print(f"PRODUCE {slug}", flush=True)
    run_synth([
        "produce", "--profile", "files", "--quality-profile", "production16",
        "--source", str(repo / "source" / f"{slug}.vibe"),
        "--input", "actuation.vibe", "vibe", str(repo / "source" / "actuation.vibe"),
        "--out", str(run / f"{slug}.hmc"),
        "--export-dir", str(export),
    ], run / "produce.log")
    dist = repo / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    shutil.copytree(export, dist)
    shutil.copy2(run / f"{slug}.hmc", dist / f"{slug}.hmc")
    iri = f"https://qualia.poiesis.org/entities/{slug}"
    for src_name, out_name in (("index.n3", "index.q42"), ("artefact.n3", "artefact.q42")):
        run_synth([
            "compile", "--source", str(repo / "ontology" / src_name),
            "--out", str(run / out_name), "--format", "n3", "--context-iri", iri,
        ], run / f"compile-{out_name}.log")
        shutil.copy2(run / out_name, dist / out_name)
    prev = repo / "previews"
    for name in ("turnaround.png", "blueprint.svg", "spectral-slice.png", "surface-albedo.png", "surface-normal.png", "surface-orm.png"):
        src = dist / name
        if src.is_file():
            shutil.copy2(src, prev / name)
    preview_dir = run / "preview"
    print(f"PREVIEW {slug}", flush=True)
    run_synth([
        "preview", "--asset", str(dist / f"{slug}.10d"), "--out", str(preview_dir),
    ], run / "preview.log")
    for name in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "turnaround.png", "blueprint.svg", "review-receipt.json"):
        src = preview_dir / name
        if src.is_file():
            shutil.copy2(src, prev / name)
    print(f"INSTALLED {repo}", flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Produce TW-04 parliamentary landmarks")
    parser.add_argument("--only", action="append", default=[])
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args()
    wanted = set(args.only)
    if not args.sources_only and not SYNTH.is_file():
        raise SystemExit(f"missing {SYNTH}")
    RUNS.mkdir(parents=True, exist_ok=True)
    for spec in SPECS:
        if wanted and spec["slug"] not in wanted:
            continue
        if args.sources_only:
            repo = POIESIS / spec["slug"]
            built = Build()
            spec["builder"](built)
            repo.mkdir(parents=True, exist_ok=True)
            write_repo_texts(spec, built, repo)
            print(f"SOURCES {spec['slug']}", flush=True)
        else:
            install_one(spec)
    return 0


if __name__ == "__main__":
    sys.exit(main())
