#!/usr/bin/env python3
"""TW-17: eleven Australian bees, beetles, ants, and a cathedral termite.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One species, one eco-intent directory. The generator stays under
scripts/world-expansion. Produce staging is create-only under
target-prod/runs, then installed into C:\\github\\eco-intent\\<slug>\\.
No scripts are written inside eco-intent. Does not commit.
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

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-17"


def n(value: float) -> str:
    # Five decimals keeps a 4 mm bee wing from collapsing while the loft source stays inside the produce budget.
    text = f"{float(value):.5f}"
    if text in {"-0.00000", "0.00000"}:
        return "0.00000"
    return text


def vadd(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def vsub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def vmul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def vdot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def vcross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def vlen(a):
    return math.sqrt(max(vdot(a, a), 0.0))


def vnorm(a):
    length = vlen(a)
    if length < 1e-12:
        return (0.0, 1.0, 0.0)
    return vmul(a, 1.0 / length)


def vlerp(a, b, t):
    return vadd(vmul(a, 1.0 - t), vmul(b, t))


def basis(axis):
    ax = vnorm(axis)
    helper = (0.0, 1.0, 0.0) if abs(ax[1]) < 0.85 else (1.0, 0.0, 0.0)
    right = vnorm(vcross(helper, ax))
    up = vnorm(vcross(ax, right))
    return ax, right, up


def ellipse_ring(center, right, up, rx, ry, sides=16, scallop=0.0):
    pts = []
    for i in range(sides):
        ang = 2.0 * math.pi * i / sides
        wave = 1.0 + scallop * math.cos(6.0 * ang)
        pts.append(vadd(center, vadd(vmul(right, math.cos(ang) * wave * rx), vmul(up, math.sin(ang) * wave * ry))))
    return pts


def tube_sections(p0, p1, r0, r1, rings=3, sides=16, bulge=0.08):
    axis = vsub(p1, p0)
    if vlen(axis) < 1e-6:
        axis = (0.0, 0.0, 1e-4)
        p1 = vadd(p0, axis)
    _ax, right, up = basis(axis)
    sections = []
    for i in range(rings):
        t = i / (rings - 1)
        swell = 1.0 + bulge * math.sin(math.pi * t)
        center = vlerp(p0, p1, t)
        radius = max((r0 + (r1 - r0) * t) * swell, 8e-5)
        if i == 0:
            radius *= 1.20
        sections.append(ellipse_ring(center, right, up, radius, radius * 0.92, sides))
    return sections


def ribbon_sections(origin, span_dir, chord_dir, length, chord, thick, rings=4):
    span = vnorm(span_dir)
    chord_n = vnorm(chord_dir)
    if abs(vdot(span, chord_n)) > 0.92:
        helper = (0.0, 1.0, 0.0) if abs(span[1]) < 0.85 else (1.0, 0.0, 0.0)
        chord_n = vnorm(vcross(span, helper))
    thick_n = vnorm(vcross(span, chord_n))
    sections = []
    for i in range(rings):
        t = i / (rings - 1)
        silhouette = 0.34 + 0.66 * math.sin(math.pi * max(t, 0.04)) ** 0.7
        c = max(chord * silhouette, 1.6e-4)
        th = max(thick * (1.0 - 0.25 * t), 1.2e-4)
        if i == 0:
            c *= 1.20
            th *= 1.20
        center = vadd(origin, vmul(span, length * t))
        sections.append(ellipse_ring(center, chord_n, thick_n, max(c * 0.5, 1e-5), th * 0.5, scallop=0.08))
    return sections


def ellipse_loft(p0, p1, right, up, rx0, ry0, rx1, ry1, rings=4):
    sections = []
    for i in range(rings):
        t = i / (rings - 1)
        swell = 1.0 + 0.10 * math.sin(math.pi * t)
        collar = 1.20 if i == 0 else 1.0
        center = vlerp(p0, p1, t)
        sections.append(
            ellipse_ring(
                center,
                right,
                up,
                max((rx0 + (rx1 - rx0) * t) * swell * collar, 1e-5),
                max((ry0 + (ry1 - ry0) * t) * swell * collar, 1e-5),
                scallop=0.045,
            )
        )
    return sections


def rgba(rgb, metal=0.0):
    return (float(rgb[0]), float(rgb[1]), float(rgb[2]), 1.0, float(metal))


class Build:
    def __init__(self, spec):
        self.spec = spec
        self.parts = []
        self.joints = []
        self._joint_names = set()
        self.L = float(spec["length_m"])

    def add_part(self, key, parent, sections, color, rough, metal, semantic, interp="cubic"):
        self.parts.append(
            {
                "key": key,
                "parent": parent,
                "sections": sections,
                "color": (color[0], color[1], color[2], 1.0),
                "rough": rough,
                "metal": metal,
                "semantic": semantic,
                "interp": interp,
            }
        )

    def add_joint(self, name, parent, pos, length, swing=0.7, twist=0.4, regime=0):
        if name in self._joint_names:
            raise RuntimeError(f"duplicate joint {name}")
        self._joint_names.add(name)
        self.joints.append(
            {
                "name": name,
                "parent": parent,
                "pos": pos,
                "length": max(length, self.L * 0.02),
                "swing": swing,
                "twist": twist,
                "regime": regime,
            }
        )

    def tube(self, key, parent, p0, p1, r0, r1, color, rough, metal, semantic, joint=None, swing=0.75, twist=0.4, regime=0, bulge=0.06, embed=None, interp="cubic"):
        # Extend each tube through the shared joint so end caps interpenetrate.
        # A shared centre point alone reads as an exploded gap once the loft
        # rings sit on different planes.
        axis = vsub(p1, p0)
        length = vlen(axis)
        direction = vnorm(axis) if length > 1e-8 else (0.0, 0.0, 1.0)
        if embed is None:
            embed = 0.95 * max(r0, r1, 1e-6)
        a = vsub(p0, vmul(direction, embed))
        b = vadd(p1, vmul(direction, embed))
        self.add_part(key, parent, tube_sections(a, b, r0, r1, bulge=bulge), color, rough, metal, semantic, interp=interp)
        if joint:
            self.add_joint(joint, parent if parent else None, p0, max(length, self.L * 0.02), swing, twist, regime)

    def shift_to_ground(self):
        ys = [p[1] for part in self.parts for ring in part["sections"] for p in ring]
        if not ys:
            raise RuntimeError("no vertices")
        min_y = min(ys)
        delta = -min_y
        for part in self.parts:
            part["sections"] = [[(p[0], p[1] + delta, p[2]) for p in ring] for ring in part["sections"]]
        for joint in self.joints:
            x, y, z = joint["pos"]
            joint["pos"] = (x, y + delta, z)
        self.aabb_min, self.aabb_max = self._aabb()
        if abs(self.aabb_min[1]) > 1e-6:
            raise RuntimeError(f"ground contact failed: {self.aabb_min[1]}")
        self.aabb_min = (self.aabb_min[0], 0.0, self.aabb_min[2])

    def _aabb(self):
        pts = [p for part in self.parts for ring in part["sections"] for p in ring]
        xs = [p[0] for p in pts]
        ys = [p[1] for p in pts]
        zs = [p[2] for p in pts]
        return (min(xs), min(ys), min(zs)), (max(xs), max(ys), max(zs))


def species_table():
    # Public bioregion centroids for the strata column only. Not residential sites.
    return [
        {
            "slug": "amegilla-cingulata",
            "title": "Blue-banded bee",
            "binomial": "Amegilla cingulata",
            "order": "Hymenoptera",
            "family": "Apidae",
            "kind": "bee",
            "length_m": 0.012,
            "mass_kg": 8e-5,
            "buzz_hz": 350.0,
            "overtone_hz": 700.0,
            "thin_film_nm": 450.0,
            "coat": 0.18,
            "seed": 17017,
            "lat": -33.87,
            "lon": 151.21,
            "cue": "thoracic sonication buzz used in buzz pollination",
            "face": "blue-black with pale facial pile and four metallic blue metasomal bands",
        },
        {
            "slug": "amegilla-bombiformis",
            "title": "Teddy bear bee",
            "binomial": "Amegilla bombiformis",
            "order": "Hymenoptera",
            "family": "Apidae",
            "kind": "bee",
            "length_m": 0.016,
            "mass_kg": 1.5e-4,
            "buzz_hz": 180.0,
            "overtone_hz": 360.0,
            "thin_film_nm": 80.0,
            "coat": 0.08,
            "seed": 17018,
            "lat": -33.75,
            "lon": 151.05,
            "cue": "low warm flight buzz",
            "face": "dense golden pile, rounded thorax, dark abdominal bands",
        },
        {
            "slug": "tetragonula-carbonaria",
            "title": "Sugarbag stingless bee",
            "binomial": "Tetragonula carbonaria",
            "order": "Hymenoptera",
            "family": "Apidae",
            "kind": "bee",
            "length_m": 0.004,
            "mass_kg": 1e-5,
            "buzz_hz": 460.0,
            "overtone_hz": 920.0,
            "thin_film_nm": 80.0,
            "coat": 0.05,
            "seed": 17019,
            "lat": -27.47,
            "lon": 153.03,
            "cue": "small high stingless-bee buzz",
            "face": "compact black body, short wings, cream facial mark",
        },
        {
            "slug": "xylocopa-aruana",
            "title": "Great carpenter bee",
            "binomial": "Xylocopa aruana",
            "order": "Hymenoptera",
            "family": "Apidae",
            "kind": "bee",
            "length_m": 0.023,
            "mass_kg": 4e-4,
            "buzz_hz": 140.0,
            "overtone_hz": 280.0,
            "thin_film_nm": 90.0,
            "coat": 0.35,
            "seed": 17020,
            "lat": -16.92,
            "lon": 145.77,
            "cue": "deep carpenter-bee flight buzz",
            "face": "robust glossy black abdomen and bright yellow thoracic pile",
        },
        {
            "slug": "anoplognathus-pallidicollis",
            "title": "Christmas beetle",
            "binomial": "Anoplognathus pallidicollis",
            "order": "Coleoptera",
            "family": "Scarabaeidae",
            "kind": "beetle",
            "length_m": 0.022,
            "mass_kg": 5e-4,
            "buzz_hz": 1800.0,
            "overtone_hz": 2400.0,
            "thin_film_nm": 520.0,
            "coat": 0.62,
            "seed": 17021,
            "lat": -35.30,
            "lon": 149.13,
            "cue": "elytral stridulation",
            "face": "pale gold metallic elytra, pale pronotum, darker head",
        },
        {
            "slug": "lamprima-aurata",
            "title": "Golden stag beetle",
            "binomial": "Lamprima aurata",
            "order": "Coleoptera",
            "family": "Lucanidae",
            "kind": "beetle",
            "length_m": 0.025,
            "mass_kg": 1e-3,
            "buzz_hz": 1500.0,
            "overtone_hz": 2100.0,
            "thin_film_nm": 560.0,
            "coat": 0.58,
            "seed": 17022,
            "lat": -35.28,
            "lon": 149.10,
            "cue": "mandible stridulation",
            "face": "metallic gold-green male with enlarged forward mandibles",
        },
        {
            "slug": "eupoecila-australasiae",
            "title": "Fiddler beetle",
            "binomial": "Eupoecila australasiae",
            "order": "Coleoptera",
            "family": "Scarabaeidae",
            "kind": "beetle",
            "length_m": 0.018,
            "mass_kg": 4e-4,
            "buzz_hz": 1300.0,
            "overtone_hz": 1900.0,
            "thin_film_nm": 480.0,
            "coat": 0.28,
            "seed": 17023,
            "lat": -35.31,
            "lon": 149.15,
            "cue": "short scarab stridulation",
            "face": "green elytra with yellow fiddle markings and a dark head",
        },
        {
            "slug": "myrmecia-gulosa",
            "title": "Red bull ant",
            "binomial": "Myrmecia gulosa",
            "order": "Hymenoptera",
            "family": "Formicidae",
            "kind": "ant",
            "length_m": 0.022,
            "mass_kg": 1.5e-4,
            "buzz_hz": 880.0,
            "overtone_hz": 1320.0,
            "thin_film_nm": 70.0,
            "coat": 0.12,
            "seed": 17024,
            "lat": -33.80,
            "lon": 151.10,
            "cue": "bull-ant stridulation",
            "face": "red head and mesosoma, black gaster, long toothed mandibles",
        },
        {
            "slug": "myrmecia-pilosula",
            "title": "Jack jumper ant",
            "binomial": "Myrmecia pilosula",
            "order": "Hymenoptera",
            "family": "Formicidae",
            "kind": "ant",
            "length_m": 0.012,
            "mass_kg": 4e-5,
            "buzz_hz": 1100.0,
            "overtone_hz": 1600.0,
            "thin_film_nm": 70.0,
            "coat": 0.08,
            "seed": 17025,
            "lat": -42.88,
            "lon": 147.33,
            "cue": "jack-jumper stridulation",
            "face": "black body, orange legs and mandibles, raised forelegs",
        },
        {
            "slug": "oecophylla-smaragdina",
            "title": "Green tree weaver ant",
            "binomial": "Oecophylla smaragdina",
            "order": "Hymenoptera",
            "family": "Formicidae",
            "kind": "ant",
            "length_m": 0.008,
            "mass_kg": 1e-5,
            "buzz_hz": 1280.0,
            "overtone_hz": 1760.0,
            "thin_film_nm": 90.0,
            "coat": 0.16,
            "seed": 17026,
            "lat": -16.47,
            "lon": 145.42,
            "cue": "weaver-ant contact stridulation",
            "face": "slender emerald worker with a long petiole and long legs",
        },
        {
            "slug": "nasutitermes-triodiae",
            "title": "Cathedral termite",
            "binomial": "Nasutitermes triodiae",
            "order": "Blattodea",
            "family": "Termitidae",
            "kind": "termite",
            "length_m": 0.005,
            "mass_kg": 5e-6,
            "buzz_hz": 90.0,
            "overtone_hz": 420.0,
            "thin_film_nm": 60.0,
            "coat": 0.02,
            "seed": 17027,
            "lat": -17.50,
            "lon": 133.50,
            "cue": "soft head-knock and rustle",
            "face": "pale nasute soldier with a projecting snout; mound is not baked",
        },
    ]


def _leg(build, side, slot, attach, reach, color, raised=False):
    """Coxa-femur-tibia-tarsus stepping down. The tarsus tip is the sole.

    Earlier poses put an absolute foot height above a tibia that had already
    passed through the ground, so the tarsus ran back upward and read as a
    detached spike. The attach point is inside the body; each segment embeds
    through the next joint.
    """
    L = build.L
    s = -1.0 if side == "l" else 1.0
    yaw = (0.68, 0.02, -0.60)[slot]
    r_cox = 0.042 * L
    r_fem = 0.030 * L
    r_tib = 0.020 * L
    r_tar = 0.013 * L
    sole = max(attach[1] * 0.62, 0.34 * L) if raised else r_tar * 0.2
    drop = max(attach[1] - sole, 0.08 * L)
    out = 0.28 * L * reach
    fwd = math.sin(yaw) * 0.20 * L * reach
    p0 = attach
    p1 = (p0[0] + s * out * 0.20, p0[1] - drop * 0.12, p0[2] + fwd * 0.18)
    p2 = (p0[0] + s * out * 0.58, p0[1] - drop * 0.46, p0[2] + fwd * 0.55)
    p3 = (p0[0] + s * out * 0.86, sole + max(0.07 * L, drop * 0.20), p0[2] + fwd * 0.88)
    p4 = (p0[0] + s * out * 1.02, sole, p0[2] + fwd)
    if p3[1] <= p4[1] + r_tar:
        p3 = (p3[0], p4[1] + 0.08 * L, p3[2])
    tag = f"{side}{slot}"
    build.tube(f"coxa_{tag}", "thorax", p0, p1, r_cox, r_cox * 0.82, color, 0.48, 0.04, f"UBERON:0002527#coxa_{tag}", joint=f"coxa_{tag}", swing=0.9, twist=0.35)
    build.tube(f"femur_{tag}", f"coxa_{tag}", p1, p2, r_fem, r_fem * 0.78, color, 0.46, 0.04, f"UBERON:0000978#femur_{tag}", joint=f"femur_{tag}", swing=1.0, twist=0.4)
    build.tube(f"tibia_{tag}", f"femur_{tag}", p2, p3, r_tib, r_tib * 0.72, color, 0.44, 0.03, f"UBERON:0000979#tibia_{tag}", joint=f"tibia_{tag}", swing=1.05, twist=0.35)
    build.tube(f"tarsus_{tag}", f"tibia_{tag}", p3, p4, r_tar, r_tar * 0.45, color, 0.4, 0.02, f"UBERON:0000980#tarsus_{tag}", joint=f"tarsus_{tag}", swing=0.8, twist=0.3)
    return p0, out, drop


def _antenna(build, side, origin, color, style):
    L = build.L
    s = -1.0 if side == "l" else 1.0
    if style == "lamellate":
        tip = (origin[0] + s * 0.10 * L, origin[1] + 0.04 * L, origin[2] + 0.08 * L)
        build.tube(f"scape_{side}", "head", origin, tip, 0.012 * L, 0.010 * L, color, 0.4, 0.08, f"UBERON:0000972#scape_{side}", joint=f"antenna_{side}", swing=0.8, twist=0.5, regime=1)
        for i, fan in enumerate((-0.4, 0.0, 0.4)):
            leaf_tip = (tip[0] + s * 0.045 * L, tip[1] + 0.01 * L + fan * 0.02 * L, tip[2] + 0.05 * L)
            build.add_part(
                f"club_{side}_{i}",
                f"scape_{side}",
                ribbon_sections(tip, vsub(leaf_tip, tip), (s, 0.2, 0.0), vlen(vsub(leaf_tip, tip)), 0.03 * L, 0.008 * L),
                color,
                0.35,
                0.1,
                f"UBERON:0000972#antennal_club_{side}_{i}",
            )
        return
    elbow = (origin[0] + s * 0.06 * L, origin[1] + 0.10 * L, origin[2] + 0.04 * L)
    if style == "short":
        tip = (elbow[0] + s * 0.04 * L, elbow[1] + 0.02 * L, elbow[2] + 0.06 * L)
        r0 = 0.010 * L
    else:
        tip = (elbow[0] + s * 0.16 * L, elbow[1] - 0.02 * L, elbow[2] + 0.22 * L)
        r0 = 0.012 * L
    build.tube(f"scape_{side}", "head", origin, elbow, r0, r0 * 0.8, color, 0.42, 0.05, f"UBERON:0000972#scape_{side}", joint=f"antenna_{side}", swing=1.0, twist=0.6, regime=1)
    build.tube(f"flagellum_{side}", f"scape_{side}", elbow, tip, r0 * 0.7, r0 * 0.35, color, 0.4, 0.04, f"UBERON:0000972#flagellum_{side}", joint=f"flagellum_{side}", swing=0.9, twist=0.5, regime=1)


def _eyes(build, head_c, rx, color=(0.02, 0.02, 0.03)):
    L = build.L
    for side, s in (("l", -1.0), ("r", 1.0)):
        c = (head_c[0] + s * rx * 0.85, head_c[1] + rx * 0.15, head_c[2] + rx * 0.15)
        build.tube(
            f"eye_{side}",
            "head",
            (c[0], c[1], c[2] - 0.02 * L),
            (c[0], c[1], c[2] + 0.025 * L),
            0.045 * L,
            0.04 * L,
            color,
            0.12,
            0.05,
            f"UBERON:0000019#compound_eye_{side}",
            bulge=0.2,
        )


def _plate_ring(center, chord, thick, half_c, half_t):
    """18-point scalloped membrane. Chord is the long axis, not a rectangular plate."""
    ring = []
    for i in range(16):
        ang = 2.0 * math.pi * i / 16.0
        wave = 1.0 + 0.10 * math.cos(6.0 * ang)
        ring.append(
            vadd(
                center,
                vadd(vmul(chord, math.cos(ang) * wave * half_c), vmul(thick, math.sin(ang) * wave * half_t)),
            )
        )
    return ring


def _membrane(origin, span_dir, length, half_chord, half_thick, rings=4):
    """One frame for the whole wing. A lateral chord is an edge-on ray in side view."""
    span = vnorm(span_dir)
    chord = vnorm((0.0, span[2], -span[1]))
    if vlen(chord) < 0.2:
        chord = (0.0, 0.0, 1.0)
    if chord[2] < 0.0:
        chord = vmul(chord, -1.0)
    thick = vnorm(vcross(span, chord))
    sections = []
    for i in range(rings):
        t = i / (rings - 1)
        half_c = max(half_chord * (0.28 + 0.72 * math.sin(math.pi * max(t, 0.05)) ** 0.65), half_chord * 0.22)
        half_t = max(half_thick * (1.0 - 0.15 * t), half_c * 0.08, 1.0e-4)
        if i == 0:
            half_c *= 1.20
            half_t *= 1.20
        center = vadd(origin, vmul(span, length * t))
        sections.append(_plate_ring(center, chord, thick, half_c, half_t))
    return sections


def _wings(build, hinge, fore, hind, color, spread=0.55):
    L = build.L
    for side, s in (("l", -1.0), ("r", 1.0)):
        fore_dir = (s * spread * 0.45, 0.84, -0.36)
        hind_dir = (s * spread * 0.32, 0.40, -0.86)
        # Root sits inside the thorax. The old costa ray is not a third wing.
        fore_root = (hinge[0] + s * 0.03 * L, hinge[1] - 0.07 * L, hinge[2] - 0.01 * L)
        hind_root = (hinge[0] + s * 0.025 * L, hinge[1] - 0.09 * L, hinge[2] - 0.045 * L)
        build.add_part(
            f"forewing_{side}",
            "thorax",
            _membrane(fore_root, fore_dir, fore, 0.20 * L, 0.012 * L),
            color,
            0.22,
            0.02,
            f"UBERON:0000023#forewing_{side}",
            interp="cubic",
        )
        build.add_joint(f"forewing_{side}", "thorax", fore_root, fore, swing=1.3, twist=0.5, regime=1)
        build.add_part(
            f"hindwing_{side}",
            "thorax",
            _membrane(hind_root, hind_dir, hind, 0.15 * L, 0.010 * L),
            color,
            0.22,
            0.02,
            f"UBERON:0003510#hindwing_{side}",
            interp="cubic",
        )
        build.add_joint(f"hindwing_{side}", "thorax", hind_root, hind, swing=1.2, twist=0.45, regime=1)


def _mandible(build, side, origin, tip, color, r0, r1, tooth=False):
    s = -1.0 if side == "l" else 1.0
    build.tube(
        f"mandible_{side}",
        "head",
        origin,
        tip,
        r0,
        r1,
        color,
        0.28,
        0.35,
        f"UBERON:0001684#mandible_{side}",
        joint=f"mandible_{side}",
        swing=1.15,
        twist=0.25,
        bulge=0.12,
    )
    if tooth:
        mid = vlerp(origin, tip, 0.55)
        tooth_tip = (mid[0] + s * r0 * 1.4, mid[1] - r0, mid[2] + r0)
        build.tube(f"mandible_tooth_{side}", f"mandible_{side}", mid, tooth_tip, r0 * 0.45, r1 * 0.3, color, 0.3, 0.3, f"UBERON:0001684#mandibular_tooth_{side}")


def build_bee(spec):
    b = Build(spec)
    L = b.L
    slug = spec["slug"]
    if slug == "amegilla-cingulata":
        thorax_c, abdomen_c, band_c = (0.62, 0.42, 0.16), (0.06, 0.07, 0.09), (0.10, 0.45, 0.95)
        head_c, leg_c, wing_c, face_c = (0.08, 0.09, 0.11), (0.10, 0.10, 0.12), (0.75, 0.82, 0.90), (0.85, 0.78, 0.55)
        pile, stance, reach, bands = 1.05, 0.50, 1.05, 4
    elif slug == "amegilla-bombiformis":
        thorax_c, abdomen_c, band_c = (0.78, 0.52, 0.16), (0.55, 0.34, 0.10), (0.12, 0.08, 0.05)
        head_c, leg_c, wing_c, face_c = (0.45, 0.28, 0.10), (0.35, 0.22, 0.10), (0.42, 0.62, 0.90), (0.90, 0.72, 0.30)
        pile, stance, reach, bands = 1.38, 0.55, 1.0, 3
    elif slug == "tetragonula-carbonaria":
        thorax_c, abdomen_c, band_c = (0.08, 0.08, 0.09), (0.05, 0.05, 0.06), (0.55, 0.48, 0.32)
        head_c, leg_c, wing_c, face_c = (0.07, 0.07, 0.08), (0.10, 0.09, 0.08), (0.45, 0.68, 0.92), (0.92, 0.72, 0.18)
        pile, stance, reach, bands = 0.92, 0.46, 0.9, 1
    else:
        thorax_c, abdomen_c, band_c = (0.10, 0.10, 0.11), (0.04, 0.04, 0.05), (0.95, 0.78, 0.10)
        head_c, leg_c, wing_c, face_c = (0.06, 0.06, 0.07), (0.08, 0.08, 0.09), (0.70, 0.74, 0.78), (0.15, 0.12, 0.08)
        pile, stance, reach, bands = 1.12, 0.48, 1.05, 1
    H = stance * L
    thorax_r = 0.15 * L * pile
    b.add_joint("thorax", None, (0.0, H, 0.0), 0.22 * L, swing=0.35, twist=0.2)
    b.tube(
        "thorax",
        None,
        (0.0, H, -0.10 * L),
        (0.0, H, 0.22 * L),
        thorax_r,
        thorax_r * 0.86,
        thorax_c,
        0.62 if pile > 1.15 else 0.4,
        0.06,
        "UBERON:0000915#mesosoma",
        bulge=0.18,
        interp="cubic",
    )
    if slug == "xylocopa-aruana":
        b.tube("thoracic_pile", "thorax", (0.0, H + 0.06 * L, -0.04 * L), (0.0, H + 0.07 * L, 0.16 * L), 0.12 * L, 0.10 * L, (0.93, 0.75, 0.12), 0.7, 0.02, "UBERON:0000973#thoracic_pile", bulge=0.25, interp="cubic")
    abd_r0 = 0.145 * L
    b.tube(
        "abdomen",
        "thorax",
        (0.0, H * 0.96, -0.02 * L),
        (0.0, H * 0.88, -0.62 * L),
        abd_r0,
        0.06 * L,
        abdomen_c,
        0.34,
        0.12 if slug == "xylocopa-aruana" else 0.04,
        "UBERON:0000916#metasoma",
        joint="abdomen",
        swing=0.45,
        twist=0.25,
        bulge=0.16,
        interp="cubic",
    )
    # Wide tergite sleeves, not hairline ridges. They sit on the metasoma axis
    # and outrank the abdomen radius so the band reads in side view.
    for i in range(bands):
        z_front = -0.12 * L - i * 0.12 * L
        col = band_c if i % 2 == 0 else abdomen_c
        if slug == "amegilla-cingulata":
            col = band_c if i % 2 == 0 else (0.02, 0.02, 0.03)
        band_r = abd_r0 * (1.08 - 0.06 * i)
        b.tube(
            f"band_{i}",
            "abdomen",
            (0.0, H * 0.94, z_front),
            (0.0, H * 0.91, z_front - 0.07 * L),
            band_r,
            band_r * 0.96,
            col,
            0.18 if col == band_c else 0.42,
            0.62 if slug == "amegilla-cingulata" and col == band_c else 0.08,
            f"UBERON:0000916#metasomal_band_{i}",
            bulge=0.04,
            embed=0.01 * L,
            interp="cubic",
        )
    head_p0 = (0.0, H * 1.02, 0.14 * L)
    head_p1 = (0.0, H * 1.0, 0.40 * L)
    b.tube("head", "thorax", head_p0, head_p1, 0.11 * L, 0.09 * L, head_c, 0.36, 0.08, "UBERON:0000033#head_capsule", joint="head", swing=0.6, twist=0.4, bulge=0.16)
    _eyes(b, vlerp(head_p0, head_p1, 0.55), 0.11 * L)
    b.tube(
        "face",
        "head",
        (0.0, H * 1.08, 0.30 * L),
        (0.0, H * 1.06, 0.40 * L),
        0.045 * L,
        0.03 * L,
        face_c,
        0.55,
        0.02,
        "UBERON:0000033#facial_pile",
        bulge=0.1,
    )
    # No loose mouth rod. A thin proboscis loft read as a detached stick under the head.
    for side, s in (("l", -1.0), ("r", 1.0)):
        origin = (s * 0.05 * L, H * 0.9, 0.34 * L)
        tip = (s * 0.10 * L, H * 0.78, 0.46 * L)
        _mandible(b, side, origin, tip, (0.18, 0.12, 0.08), 0.018 * L, 0.008 * L, tooth=False)
        _antenna(b, side, (s * 0.04 * L, H * 1.12, 0.30 * L), head_c, "elbow")
    _wings(b, (0.0, H + 0.12 * L * pile, 0.04 * L), 1.05 * L, 0.72 * L, wing_c, spread=0.85 if slug == "xylocopa-aruana" else 0.5)
    for slot in range(3):
        z = (0.12, 0.02, -0.06)[slot] * L
        for side, s in (("l", -1.0), ("r", 1.0)):
            _leg(b, side, slot, (s * 0.06 * L, H - 0.02 * L, z), reach, leg_c, raised=False)
    return b


def build_beetle(spec):
    b = Build(spec)
    L = b.L
    slug = spec["slug"]
    # High enough that coxae leave the venter and the tarsi, not the belly, meet y=0.
    H = 0.62 * L
    if slug == "anoplognathus-pallidicollis":
        ely_c, pron_c, head_c = (0.86, 0.68, 0.28), (0.12, 0.42, 0.16), (0.08, 0.07, 0.06)
        leg_c, mark_c, metal = (0.08, 0.08, 0.10), None, 0.82
        mand_len = 0.10 * L
    elif slug == "lamprima-aurata":
        ely_c, pron_c, head_c = (0.15, 0.62, 0.28), (0.20, 0.55, 0.18), (0.72, 0.48, 0.12)
        leg_c, mark_c, metal = (0.18, 0.40, 0.16), None, 0.8
        mand_len = 0.42 * L
    else:
        ely_c, pron_c, head_c = (0.08, 0.45, 0.16), (0.10, 0.40, 0.14), (0.08, 0.08, 0.07)
        leg_c, mark_c, metal = (0.10, 0.10, 0.09), (0.93, 0.78, 0.12), 0.25
        mand_len = 0.08 * L
    b.add_joint("thorax", None, (0.0, H * 0.86, 0.06 * L), 0.2 * L, 0.3, 0.15)
    # Pronotum shares the elytra dorsal line. The old short loft was a block above the join.
    shell_y0 = H * 0.86
    shell_y1 = H * 0.78
    b.add_part(
        "thorax",
        None,
        ellipse_loft(
            (0.0, shell_y0 + 0.012 * L, 0.24 * L),
            (0.0, shell_y0, -0.08 * L),
            (1.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            0.13 * L,
            0.050 * L,
            0.15 * L,
            0.058 * L,
        ),
        pron_c,
        0.28,
        metal,
        "UBERON:0005913#pronotum",
        interp="cubic",
    )
    b.tube("abdomen", "thorax", (0.0, shell_y0, 0.08 * L), (0.0, shell_y1, -0.50 * L), 0.11 * L, 0.055 * L, (0.12, 0.08, 0.05), 0.5, 0.05, "UBERON:0000916#abdomen", joint="abdomen", swing=0.2, twist=0.1, bulge=0.1, interp="cubic", embed=0.04 * L)
    head0 = (0.0, shell_y0 + 0.01 * L, 0.02 * L)
    head1 = (0.0, shell_y0 - 0.008 * L, 0.28 * L)
    b.tube("head", "thorax", head0, head1, 0.10 * L, 0.078 * L, head_c, 0.32, metal * 0.6, "UBERON:0000033#head_capsule", joint="head", swing=0.45, twist=0.3, bulge=0.10, interp="cubic", embed=0.09 * L)
    _eyes(b, vlerp(head0, head1, 0.55), 0.09 * L)
    # Closed elytra: a flat shell seated in the abdomen, not a lid floating above it.
    # Shell centerline is the abdomen axis so the elytra are a dorsal skin, not a lid.
    for side, s in (("l", -1.0), ("r", 1.0)):
        p0 = (s * 0.015 * L, shell_y0, 0.08 * L)
        p1 = (s * 0.04 * L, shell_y1, -0.48 * L)
        b.add_part(
            f"elytron_{side}",
            "thorax",
            ellipse_loft(p0, p1, (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), 0.125 * L, 0.055 * L, 0.055 * L, 0.028 * L),
            ely_c,
            0.18 if metal > 0.5 else 0.32,
            metal,
            f"UBERON:0005664#elytron_{side}",
        )
        b.add_joint(f"elytron_{side}", "thorax", p0, 0.5 * L, swing=1.1, twist=0.2, regime=0)
        hind_dir = vnorm((s * 0.02, -0.25, -1.0))
        hind_origin = (p0[0], p0[1] - 0.035 * L, p0[2] - 0.05 * L)
        hind_root = vsub(hind_origin, vmul(hind_dir, 0.03 * L))
        b.add_part(
            f"hindwing_{side}",
            f"elytron_{side}",
            ribbon_sections(hind_root, hind_dir, (s, 0.05, 0.0), 0.22 * L, 0.028 * L, 0.003 * L),
            (0.22, 0.14, 0.06),
            0.25,
            0.02,
            f"UBERON:0003510#membranous_hindwing_{side}",
        )
        b.add_joint(f"hindwing_{side}", f"elytron_{side}", hind_origin, 0.4 * L, swing=1.2, twist=0.4, regime=1)
    if mark_c:
        for side, s in (("l", -1.0), ("r", 1.0)):
            p0 = (s * 0.05 * L, shell_y0 + 0.012 * L, -0.02 * L)
            p1 = (s * 0.07 * L, shell_y1 + 0.012 * L, -0.34 * L)
            b.add_part(
                f"fiddle_{side}",
                f"elytron_{side}",
                ribbon_sections(p0, vsub(p1, p0), (s * 0.2, 1.0, 0.0), vlen(vsub(p1, p0)), 0.055 * L, 0.014 * L),
                mark_c,
                0.3,
                0.15,
                f"UBERON:0005664#fiddle_mark_{side}",
            )
    b.tube("scutellum", "thorax", (0.0, shell_y0 + 0.01 * L, 0.06 * L), (0.0, shell_y0, -0.04 * L), 0.04 * L, 0.018 * L, (0.1, 0.08, 0.06), 0.3, metal, "UBERON:0006943#scutellum", bulge=0.08, interp="cubic")
    for side, s in (("l", -1.0), ("r", 1.0)):
        origin = (s * 0.03 * L, head1[1] - 0.015 * L, head1[2] - 0.05 * L)
        if slug == "lamprima-aurata":
            tip = (s * 0.16 * L, head1[1] - 0.02 * L, head1[2] + mand_len * 0.72)
            _mandible(b, side, origin, tip, (0.78, 0.55, 0.16), 0.028 * L, 0.012 * L, tooth=True)
        else:
            tip = (s * 0.055 * L, head1[1] - 0.05 * L, head1[2] + mand_len * 0.65)
            _mandible(b, side, origin, tip, head_c, 0.016 * L, 0.008 * L, tooth=False)
        _antenna(b, side, (s * 0.035 * L, head1[1] + 0.025 * L, head1[2] - 0.07 * L), head_c, "lamellate")
    for slot in range(3):
        z = (0.04, -0.06, -0.18)[slot] * L
        for side, s in (("l", -1.0), ("r", 1.0)):
            _leg(b, side, slot, (s * 0.05 * L, H * 0.90, z), 0.95, leg_c)
    return b


def build_ant(spec):
    b = Build(spec)
    L = b.L
    slug = spec["slug"]
    if slug == "myrmecia-gulosa":
        body_c, gaster_c, leg_c, mand_c = (0.72, 0.24, 0.10), (0.08, 0.07, 0.10), (0.95, 0.78, 0.16), (0.45, 0.16, 0.08)
        reach, stance, mand_len, node = 1.55, 0.85, 0.34 * L, 1.7
        raised = False
        slender = 1.0
    elif slug == "myrmecia-pilosula":
        body_c, gaster_c, leg_c, mand_c = (0.08, 0.08, 0.09), (0.92, 0.78, 0.18), (0.86, 0.32, 0.08), (0.15, 0.45, 0.82)
        reach, stance, mand_len, node = 1.3, 0.95, 0.22 * L, 1.5
        raised = True
        slender = 0.9
    else:
        body_c, gaster_c, leg_c, mand_c = (0.12, 0.62, 0.18), (0.93, 0.78, 0.16), (0.08, 0.08, 0.09), (0.08, 0.40, 0.12)
        reach, stance, mand_len, node = 1.75, 0.7, 0.16 * L, 1.15
        raised = False
        slender = 0.72
    H = stance * L
    meso_r = 0.10 * L * slender
    b.add_joint("thorax", None, (0.0, H, 0.05 * L), 0.25 * L, 0.4, 0.2)
    b.tube("thorax", None, (0.0, H, -0.06 * L), (0.0, H * 1.01, 0.28 * L), meso_r, meso_r * 0.78, body_c, 0.38, 0.06, "UBERON:0000915#mesosoma", bulge=0.14, interp="cubic", embed=meso_r * 0.28)
    if slug == "myrmecia-pilosula":
        b.tube("mesonotal_flash", "thorax", (0.0, H + 0.035 * L, 0.02 * L), (0.0, H + 0.035 * L, 0.16 * L), 0.045 * L, 0.035 * L, (0.75, 0.18, 0.08), 0.4, 0.05, "UBERON:0000915#mesonotal_mark", bulge=0.05, interp="cubic")
    pet_r = 0.038 * L * slender
    # Ends tuck into mesosoma and gaster; the mid-node stays a visible waist.
    pet0 = (0.0, H * 0.98, -0.05 * L)
    pet1 = (0.0, H * 0.94, -0.19 * L)
    b.tube("petiole", "thorax", pet0, pet1, pet_r * 0.85, pet_r * 0.9, body_c, 0.4, 0.05, "UBERON:0002100#petiole", joint="petiole", swing=0.7, twist=0.35, bulge=0.55, interp="cubic", embed=pet_r * 0.65)
    gaster_r = 0.125 * L * (1.05 if slug != "oecophylla-smaragdina" else 0.82)
    b.tube(
        "abdomen",
        "petiole",
        (0.0, H * 0.93, -0.18 * L),
        (0.0, H * 0.86, -0.60 * L),
        gaster_r * 0.72,
        0.04 * L,
        gaster_c,
        0.32,
        0.08,
        "UBERON:0000916#gaster",
        joint="abdomen",
        swing=0.55,
        twist=0.3,
        bulge=0.28,
        interp="cubic",
        embed=pet_r * 0.8,
    )
    head0 = (0.0, H * 1.04, 0.20 * L)
    head1 = (0.0, H * 1.02, 0.48 * L)
    head_r = 0.13 * L if slug == "myrmecia-gulosa" else 0.09 * L
    b.tube("head", "thorax", head0, head1, head_r, head_r * 0.85, body_c, 0.34, 0.08, "UBERON:0000033#head_capsule", joint="head", swing=0.65, twist=0.45, bulge=0.14)
    _eyes(b, vlerp(head0, head1, 0.45), head_r * 0.7)
    for side, s in (("l", -1.0), ("r", 1.0)):
        origin = (s * head_r * 0.45, H * 0.92, 0.46 * L)
        tip = (s * (0.10 * L + mand_len * 0.35), H * 0.78, 0.46 * L + mand_len)
        _mandible(b, side, origin, tip, mand_c, 0.022 * L, 0.008 * L, tooth=slug != "oecophylla-smaragdina")
        origin_y = H * 1.16
        head_top = H * 1.04 + head_r
        # Jack-jumper scapes started above the capsule and read as a floating rod.
        if origin_y > head_top:
            origin_y = head_top - 0.025 * L
        _antenna(b, side, (s * 0.04 * L, origin_y, 0.40 * L), body_c, "elbow")
    for slot in range(3):
        z = (0.16, 0.04, -0.02)[slot] * L
        for side, s in (("l", -1.0), ("r", 1.0)):
            fore_up = raised and slot == 0
            _leg(b, side, slot, (s * 0.04 * L, H - 0.02 * L, z), reach, leg_c, raised=fore_up)
    return b


def build_termite(spec):
    b = Build(spec)
    L = b.L
    H = 0.36 * L
    cream = (0.90, 0.82, 0.55)
    head_c = (0.08, 0.07, 0.06)
    b.add_joint("thorax", None, (0.0, H, 0.0), 0.16 * L, 0.3, 0.15)
    b.tube("thorax", None, (0.0, H, -0.10 * L), (0.0, H, 0.18 * L), 0.10 * L, 0.085 * L, cream, 0.62, 0.02, "UBERON:0000915#mesosoma", bulge=0.12, interp="cubic")
    b.tube("abdomen", "thorax", (0.0, H * 0.92, -0.02 * L), (0.0, H * 0.84, -0.50 * L), 0.12 * L, 0.07 * L, (0.16, 0.42, 0.78), 0.66, 0.02, "UBERON:0000916#abdomen", joint="abdomen", swing=0.35, twist=0.2, bulge=0.18, interp="cubic")
    # Soft waist, not a node — still a separate joint so the body can flex.
    b.add_joint("petiole", "thorax", (0.0, H * 0.92, -0.02 * L), 0.08 * L, 0.4, 0.2)
    head0 = (0.0, H * 1.04, 0.10 * L)
    head1 = (0.0, H * 1.02, 0.34 * L)
    b.tube("head", "thorax", head0, head1, 0.11 * L, 0.09 * L, head_c, 0.4, 0.04, "UBERON:0000033#head_capsule", joint="head", swing=0.4, twist=0.25, bulge=0.16, interp="cubic")
    snout0 = (0.0, H * 1.00, 0.26 * L)
    snout1 = (0.0, H * 0.92, 0.62 * L)
    b.tube("nasus", "head", snout0, snout1, 0.045 * L, 0.012 * L, (0.90, 0.32, 0.08), 0.35, 0.05, "UBERON:0000033#nasute_snout", joint="nasus", swing=0.25, twist=0.1, bulge=0.02, interp="cubic", embed=0.03 * L)
    _eyes(b, (0.0, H * 1.08, 0.22 * L), 0.06 * L, color=(0.15, 0.08, 0.04))
    for side, s in (("l", -1.0), ("r", 1.0)):
        origin = (s * 0.04 * L, H * 0.9, 0.30 * L)
        tip = (s * 0.07 * L, H * 0.82, 0.38 * L)
        _mandible(b, side, origin, tip, head_c, 0.012 * L, 0.006 * L, tooth=False)
        _antenna(b, side, (s * 0.035 * L, H * 1.12, 0.24 * L), cream, "short")
    for slot in range(3):
        z = (0.08, 0.0, -0.08)[slot] * L
        for side, s in (("l", -1.0), ("r", 1.0)):
            _leg(b, side, slot, (s * 0.04 * L, H - 0.02 * L, z), 0.85, (0.70, 0.52, 0.28))
    return b


def build_model(spec):
    kind = spec["kind"]
    if kind == "bee":
        build = build_bee(spec)
    elif kind == "beetle":
        build = build_beetle(spec)
    elif kind == "ant":
        build = build_ant(spec)
    elif kind == "termite":
        build = build_termite(spec)
    else:
        raise RuntimeError(kind)
    # Resolve joint parents to names that exist. Mesh parents that are not joints
    # fall back to thorax so the kinematic tree stays acyclic and total.
    names = {joint["name"] for joint in build.joints}
    if "thorax" not in names:
        raise RuntimeError("missing thorax joint")
    for joint in build.joints:
        parent = joint["parent"]
        if parent is None:
            continue
        if parent not in names:
            joint["parent"] = "thorax"
    build.shift_to_ground()
    keys = {part["key"] for part in build.parts}
    for part in build.parts:
        if part["parent"] and part["parent"] not in keys:
            raise RuntimeError(f"{spec['slug']} part {part['key']} parent {part['parent']} missing")
    if sum(1 for part in build.parts if not part["parent"]) != 1:
        raise RuntimeError(f"{spec['slug']} needs exactly one assembly root")
    if len(build.joints) < 22:
        raise RuntimeError(f"{spec['slug']} has only {len(build.joints)} joints")
    order = {joint["name"]: index for index, joint in enumerate(build.joints)}
    for index, joint in enumerate(build.joints):
        parent = joint["parent"]
        if parent is None:
            if index != 0:
                raise RuntimeError(f"{spec['slug']} extra root joint {joint['name']}")
            continue
        if parent not in order or order[parent] >= index:
            raise RuntimeError(f"{spec['slug']} joint {joint['name']} parent {parent} is not earlier")
    return build


def fmt_sections(sections):
    rings = []
    for ring in sections:
        pts = ",".join(f"[{n(p[0])},{n(p[1])},{n(p[2])}]" for p in ring)
        rings.append("[" + pts + "]")
    return "[" + ",".join(rings) + "]"


def emit_vibe(spec, build: Build) -> str:
    slug = spec["slug"]
    iri = f"https://ecopunk.org/entity/taxa/{slug}"
    L = spec["length_m"]
    clips = clip_names(spec)
    lines = [
        f"// {spec['binomial']} ({spec['title']}) — articulated hexapod, y=0 tarsal contact.",
        f"// {spec['face']}. Non-violent observation twin. Trait length {L} m.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for part in build.parts:
        lines.append(
            f'let m_{part["key"]} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:{fmt_sections(part["sections"])},interpolation:"cubic",samples:2,caps:true}});'
        )
    part_lits = []
    for part in build.parts:
        parent = ""
        if part["parent"]:
            parent = f',parent:"{part["parent"]}"'
        c = part["color"]
        part_lits.append(
            "{"
            f'key:"{part["key"]}"{parent},mesh:m_{part["key"]},'
            f'semantic_id:"{part["semantic"]}",'
            f"color:[{n(c[0])},{n(c[1])},{n(c[2])},1.00000],"
            f"roughness:{n(part['rough'])},metallic:{n(part['metal'])},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{spec["title"]}",parts:[{",".join(part_lits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    lines.append(
        f"""
let gait = capability.invoke("qualia.biosphere.step_arthropod_gait_and_cuticle_emf", {{
    body_plan: "hexapod", gait_cycle: 0.35, stride_length_m: {n(L * 0.35)}, step_height_m: {n(L * 0.08)},
    thorax_elevation_m: {n(max(build.aabb_max[1] * 0.45, L * 0.2))}, upper_length_m: {n(L * 0.34)}, lower_length_m: {n(L * 0.32)},
    substrate_height_m: 0.0, terrain_normal: [0.0, 1.0, 0.0], thin_film_thickness_nm: {n(spec["thin_film_nm"])},
    chitin_ior: 1.56, melanin_absorption: 0.35, micro_setae_roughness: 0.4, view_dir: [0.3, 0.5, 0.8], joint_angle_rad: 0.6
}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{ mesh: frame_mesh, iterations: 4 }});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{ mesh: frame_mesh, uvs: unwrapped.uvs }});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 256, seed: {spec["seed"]}, tint: [1.0, 1.0, 1.0], contrast: 0.0, relief: {n(L * 0.02)},
    bands: [1, 1], band_strength: 0.0, roughness: 0.36, metallic: {n(0.15 if spec["kind"] == "beetle" else 0.02)}
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [1.0, 1.0, 1.0],
    roughness: {n(0.28 if spec["kind"] == "beetle" else 0.4)}, metallic: {n(0.45 if spec["kind"] == "beetle" else 0.04)},
    ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,
    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,
    albedo: surface_maps.colour, entity_iri: "{iri}", topology: true, spatial_index: true
}});
"""
    )
    joint_lits = []
    name_to_index = {joint["name"]: i for i, joint in enumerate(build.joints)}
    mass = spec["mass_kg"] / max(len(build.joints), 1)
    for joint in build.joints:
        parent = ""
        if joint["parent"] is not None:
            parent = f', parent: {name_to_index[joint["parent"]]}'
        swing = joint["swing"]
        twist = joint["twist"]
        joint_lits.append(
            "{ "
            f'iri: "{iri}#joint_{joint["name"]}"{parent}, '
            f"swing_twist_rad: [{n(swing)}, {n(swing)}, {n(-twist)}, {n(twist)}], "
            f'solver_regime: {joint["regime"]}, bone_length_m: {n(joint["length"])}, '
            f"segment_mass_kg: {mass:.8f}, epistemic_tier: 1, confidence_q8: 236 "
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {\n'
        "    source: pbr_base,\n"
        f"    joints: [{', '.join(joint_lits)}]\n"
        "});"
    )
    binds = []
    for joint in build.joints:
        x, y, z = joint["pos"]
        binds.append(
            "{ "
            f'iri: "{iri}#joint_{joint["name"]}", '
            f"world_position_m: [{n(x)}, {n(y)}, {n(z)}], "
            "world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }"
        )
    lines.append("let rig_binds = [" + ", ".join(binds) + "];")
    morph = n(L * 0.02)
    lines.append(
        f"""
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {n(L * 0.35)}, actor_group_iri: "{iri}#joint_thorax", context_iri: "{iri}"
}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {n(L * 0.35)}, actor_group_iri: "{iri}#joint_thorax", context_iri: "{iri}",
    morph_targets: [
        {{ iri: "{iri}#morph_AbdomenRespirationPulse", deltas: [ {{ vertex: 0, position_m: [{morph}, 0.0, 0.0] }}, {{ vertex: 1, position_m: [-{morph}, {n(L * 0.01)}, 0.0] }} ] }},
        {{ iri: "{iri}#morph_MandibleGape", deltas: [ {{ vertex: 2, position_m: [{morph}, {n(-L * 0.005)}, {n(L * 0.01)}] }}, {{ vertex: 3, position_m: [-{morph}, {n(-L * 0.005)}, {n(L * 0.01)}] }} ] }}
    ]
}});
let pheno_minor = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: 0.05, rest_height_m: {n(max(build.aabb_max[1], L))}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: -0.00008, initial_spring_velocity_m_s: 0.0
}});
let pheno_major = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: 0.06, rest_height_m: {n(max(build.aabb_max[1], L))}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: 0.00012, initial_spring_velocity_m_s: 0.0
}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{ length_m: [0.00005, 0.12], width_m: [0.00005, 0.12], height_m: [0.00005, 0.08], mass_kg: [{spec["mass_kg"] * 0.2:.8f}, {max(spec["mass_kg"] * 4.0, 0.002):.8f}] }},
    frame_mass_kg: {spec["mass_kg"]:.8f},
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: {spec["mass_kg"]:.8f} }},
        {{ mesh: pheno_minor.mesh, mass_kg: {spec["mass_kg"] * 0.85:.8f} }},
        {{ mesh: pheno_major.mesh, mass_kg: {spec["mass_kg"] * 1.15:.8f} }}
    ],
    mode_count: 2,
    affordances: [
        {{ action_iri: "{iri}#trigger_buzz_pollination", anchor_joint_iri: "{iri}#joint_thorax", capability_iri: "https://ecopunk.org/ontology/biosphere#BuzzPollination", topic_iri: "https://ecopunk.org/topic/buzz_pollination", category: "biological" }},
        {{ action_iri: "{iri}#trigger_myrmecochory_seed_carry", anchor_joint_iri: "{iri}#joint_mandible_l", capability_iri: "https://ecopunk.org/ontology/biosphere#MyrmecochorySeedCarry", topic_iri: "https://ecopunk.org/topic/seed_carry", category: "physical" }},
        {{ action_iri: "{iri}#trigger_eucalypt_canopy_alighting", anchor_joint_iri: "{iri}#joint_tarsus_l1", capability_iri: "https://ecopunk.org/ontology/biosphere#CanopyAlighting", topic_iri: "https://ecopunk.org/topic/canopy_perch", category: "physical" }},
        {{ action_iri: "{iri}#trigger_nonviolent_alert_retreat", anchor_joint_iri: "{iri}#joint_head", capability_iri: "https://ecopunk.org/ontology/biosphere#NonviolentRetreat", topic_iri: "https://ecopunk.org/topic/alert_retreat", category: "sensing" }}
    ],
    developmental_keyframes: [
        {{ age_days: 1.0, stage: 0, crown_scale: 0.12, trunk_scale: 0.12, lai_multiplier: 0.1 }},
        {{ age_days: 12.0, stage: 1, crown_scale: 0.45, trunk_scale: 0.4, lai_multiplier: 0.4 }},
        {{ age_days: 24.0, stage: 2, crown_scale: 0.7, trunk_scale: 0.65, lai_multiplier: 0.2 }},
        {{ age_days: 36.0, stage: 3, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }},
        {{ age_days: 120.0, stage: 4, crown_scale: 0.96, trunk_scale: 0.98, lai_multiplier: 0.7 }}
    ]
}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [{{
        graph_iri: "{iri}#tarsus_mandible_and_perch_sockets",
        role: "SemanticOverlay",
        morphology: "DirectedMultigraph",
        anchors: [
            {{ domain: "Vertex", cell_index: 0 }},
            {{ domain: "Vertex", cell_index: 1 }},
            {{ domain: "Vertex", cell_index: 2 }},
            {{ domain: "Vertex", cell_index: 3 }}
        ],
        edges: []
    }}]
}});
let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {{
    strips: [
        {{name: "{clips[0]}", start_time: 0.0, end_time: 1.2, weight: 1.0, blend_mode: "replace", start_val: [0.0, 0.0, 0.0], end_val: [0.0, {n(L)}, 0.0], transition: "sine"}},
        {{name: "{clips[1]}", start_time: 0.0, end_time: 0.8, weight: 1.0, blend_mode: "add", start_val: [0.0, 0.0, 0.0], end_val: [{n(L * 0.2)}, {n(-L * 0.1)}, {n(L * 0.4)}], transition: "sine"}},
        {{name: "{clips[2]}", start_time: 0.1, end_time: 1.0, weight: 0.8, blend_mode: "add", start_val: [0.0, 0.0, 0.0], end_val: [0.2, 0.0, 0.0], transition: "cubic"}},
        {{name: "{clips[3]}", start_time: 0.0, end_time: 0.6, weight: 0.7, blend_mode: "add", start_val: [0.0, 0.0, 0.0], end_val: [0.0, 0.4, 0.0], transition: "sine"}}
    ],
    eval_time: 0.45
}});
let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{
    keyframes: [
        {{ time: 0.0, value: [0.0, 0.0, 0.0] }},
        {{ time: 0.4, value: [0.0, {n(L * 2.0)}, 0.15] }},
        {{ time: 0.8, value: [0.0, 0.0, 0.0] }}
    ],
    fps: 24, duration: 0.8, easing: "smoothstep", property: "rotation"
}});
let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {{
    root: [0.0, {n(L * 0.4)}, 0.0], target: [{n(L * 0.35)}, 0.0, {n(L * 0.15)}], pole: [{n(L * 0.2)}, {n(L * 0.3)}, 0.0],
    upper_length: {n(L * 0.36)}, lower_length: {n(L * 0.34)}
}});
let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {{
    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],
    curr_position: [0.0, {n(L * 0.02)}, {n(L * 0.04)}], curr_rotation: [0.0, 0.01, 0.0, 0.99995], alpha: 0.5, teleport: false
}});
let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{
    bodies: [
        {{ id: "thorax", position: [0.0, {n(L * 0.4)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(L * 0.15)}, inv_mass: 0.0 }},
        {{ id: "tarsus", position: [{n(L * 0.3)}, {n(L * 0.02)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(L * 0.02)}, inv_mass: {1.0 / max(spec["mass_kg"], 1e-8):.1f} }}
    ],
    area_override: {{ bounds_min: [{n(-L * 4)}, -0.01, {n(-L * 4)}], bounds_max: [{n(L * 4)}, {n(L * 4)}, {n(L * 4)}], gravity: [0.0, -9.81, 0.0], linear_damping: 0.3, wind: [0.0, 0.0, 0.0] }},
    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0
}});
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 900, max_error: {n(L * 0.04)} }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 280, max_error: {n(L * 0.1)} }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});
let impostor_src = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh, bsdf_graph: bsdf.bsdf_json, entity_iri: "{iri}#impostor-src", topology: true, spatial_index: false
}});
let impostor = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {{
    source_10d: impostor_src, bake_octahedral_impostor: true, impostor_grid: 4, impostor_view_resolution: 16
}});
let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [{spec["lat"]:.2f}, {spec["lon"]:.2f}], base_elevation_m: 40.0, grid_side: 8, record_mode: "strata",
    strokes: [{{ op: "smooth", x: 4.0, y: 4.0, radius: 3.0, strength: 0.2, falloff: "gaussian" }}]
}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [{n(-L)}, {n(-L * 0.2)}, {n(-L)}], voxel_size: {n(max(L * 0.35, 0.001))}, grid_dims: [3, 3, 3], epoch_s: 1732060800.0,
    sources: [
        {{ position: [0.0, {n(L * 0.3)}, 0.0], e_amplitude: [12.0, 8.0, 6.0], wavelength_nm: {540.0 if spec["kind"] != "bee" else 470.0}, phase: 0.0, stokes: [0.2, 0.0, {0.15 if spec["thin_film_nm"] else 0.0}] }}
    ],
    constitutive: {{ epsilon_r: 8.0, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "chitin_cuticle_bioelectric", label: "{spec["binomial"]} cuticle EMF" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.8 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});
let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {spec["buzz_hz"]:.1f}, sample_rate: 48000, frames: 3600, amplitude: 0.35 }});
let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {spec["overtone_hz"]:.1f}, sample_rate: 48000, frames: 3600, amplitude: 0.16 }});
let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: tone_low, mode: "bandpass", cutoff_hz: {spec["buzz_hz"]:.1f}, q: 2.2, gain_db: 1.0 }});
let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {{
    tracks: [
        {{ audio: tone_filtered, gain: 0.8, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 }},
        {{ audio: tone_high, gain: 0.35, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 }}
    ],
    master_gain: 0.7
}});
let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{
    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{iri}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"
}});
let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {{
    op: "compile_vibe_bytecode",
    parameters: {{ source: "actuation.vibe" }}
}});
let mut asset = {{ files: [
    {{ key: "{slug}.10d", resource: assembly.container_10d }},
    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},
    {{ key: "{slug}-skinned.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod0.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod1.10d", resource: lod1_10d }},
    {{ key: "lods/lod2.10d", resource: lod2_10d }},
    {{ key: "lods/impostor.10d", resource: impostor.asset }},
    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},
    {{ key: "{slug}-substrate.m64", resource: substrate_m64 }},
    {{ key: "{slug}-field.emf", resource: field_emf }},
    {{ key: "{slug}-cue.qac", resource: cue_qac }},
    {{ key: "actuation.vbc", resource: vbc }},
    {{ key: "pelage-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "pelage-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "pelage-orm.png", resource: surface_pbr_set.orm }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }},
    {{ key: "_part-colors.10d", resource: assembly.container_10d }}
] }};
let _kept = [gait, pheno_minor, pheno_major, nla_eval, kf_track, ik_chain, motor_fti, xpbd_state];
"""
    )
    return "\n".join(lines) + "\n"


def clip_names(spec):
    kind = spec["kind"]
    if kind == "bee":
        return ["RestFoldedWings", "TripodWalkGait", "BuzzPollinationSonication", "FlowerNectarHover"]
    if kind == "beetle":
        return ["RestClosedElytra", "ElytraLiftFlightTakeoff", "ScarabWalk", "Stridulate"]
    if kind == "ant":
        return ["RestAlert", "TripodForageWalk", "MandibleGapeDisplay", "NonviolentRetreat"]
    return ["NasuteGuard", "ForageWalk", "HeadKnock", "NonviolentRetreat"]


def emit_actuation(spec) -> str:
    slug = spec["slug"]
    iri = f"https://ecopunk.org/entity/taxa/{slug}"
    clips = clip_names(spec)
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hexapod tarsi stay on the ground datum.
// Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{iri}",
        domain: "biosphere",
        grounded_datum_y_m: terrain_y,
        tarsal_contact_y: 0.0,
        mechanism_state: "{clips[0]}",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 1.6 * time_s);
    let gait = clamp(speed_ms / 0.08, 0.0, 1.0);
    let buzz = 0.5 + 0.5 * math.sin(two_pi * {spec["buzz_hz"]:.1f} * time_s * 0.001);
    return {{
        morph_AbdomenRespirationPulse: breath,
        morph_MandibleGape: clamp(gait * 0.35, 0.0, 1.0),
        clip_weight_{clips[0]}: 1.0 - gait,
        clip_weight_{clips[1]}: gait,
        clip_weight_{clips[2]}: buzz * (1.0 - gait),
        clip_weight_{clips[3]}: clamp(wind_ms / 6.0, 0.0, 1.0) * 0.2,
        tarsal_contact_y: 0.0
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_flower = if distance_m < 0.4 {{ 1.0 }} else {{ 0.0 }};
    let canopy = if distance_m < 1.5 {{ 1.0 }} else {{ 0.0 }};
    let retreat = if distance_m < 0.8 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        trigger_buzz_pollination: near_flower,
        trigger_myrmecochory_seed_carry: if distance_m < 0.15 {{ 1.0 }} else {{ 0.0 }},
        trigger_eucalypt_canopy_alighting: canopy,
        trigger_nonviolent_alert_retreat: retreat,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, time_of_day_01: f64) {{
    let day = if time_of_day_01 > 0.22 && time_of_day_01 < 0.82 {{ 1.0 }} else {{ 0.0 }};
    return {{
        macro_id: macro_id,
        diurnal_activity: day,
        season_or_epoch_blend: clamp(time_of_day_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(satiety_01: f64, proximity_m: f64) {{
    return {{
        entity_iri: "{iri}",
        binomial: "{spec["binomial"]}",
        satiety_01: clamp(satiety_01, 0.0, 1.0),
        proximity_m: proximity_m,
        non_violent: true,
        summary: "{slug} nominal; SKL2 rig, EONT triggers, and GTOP sockets addressable"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.01, 0.4, 0.2);
let sample_trigger = on_trigger(1.0, 0.3);
let sample_macro = on_macro(1.0, 0.45);
let sample_summary = summarize_observation(0.6, 1.2);
"""


def emit_ontology(spec) -> dict[str, str]:
    slug = spec["slug"]
    iri = f"https://ecopunk.org/entity/taxa/{slug}"
    L = spec["length_m"]
    mass = spec["mass_kg"]
    index = f"""@prefix qualia: <https://qualiadb.org/ontology/> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{iri}> a ecopunk:TaxonEmbodiment ;
    dct:title "{spec["binomial"]} — {spec["title"]}" ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    qualia:stratumL0 "tarsal_contact_and_substrate_m64" ;
    qualia:stratumL1 "skl2_hexapod_joint_tree" ;
    qualia:stratumL2 "abdomen_pulse_and_mandible_gape_mrp1" ;
    qualia:stratumL3 "chitin_cuticle_bsdf" ;
    qualia:stratumL4 "campaniform_and_chordotonal_afferents" ;
    qualia:stratumL5 "flower_perch_and_seed_carry_sockets" ;
    qualia:stratumL6QuantumPhysics "principled_bsdf_photonic_pbr_and_cuticle_emf" .
"""
    taxon = f"""@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{iri}> a ecopunk:TaxonEmbodiment , dwc:Taxon ;
    dwc:scientificName "{spec["binomial"]}" ;
    dwc:vernacularName "{spec["title"]}" ;
    dwc:family "{spec["family"]}" ;
    dwc:order "{spec["order"]}" ;
    ecopunk:adultBodyLengthM "{L}"^^xsd:double ;
    ecopunk:adultMassKg "{mass}"^^xsd:double ;
    ecopunk:bodyPlan "hexapod" ;
    ecopunk:note "{spec["face"]}. Dimensions are published handbook midpoints for rigging, not a survey of a private site. Observation is non-violent." .

<{iri}> ecopunk:hasAffordance <{iri}#trigger_buzz_pollination> ,
    <{iri}#trigger_myrmecochory_seed_carry> ,
    <{iri}#trigger_eucalypt_canopy_alighting> ,
    <{iri}#trigger_nonviolent_alert_retreat> .
<{iri}> ecopunk:hasSocket <{iri}#socket_tarsus_ground> ,
    <{iri}#socket_mandible_carry> ,
    <{iri}#socket_perch> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ecopunk:{slug.replace("-", "_")}_Shape a sh:NodeShape ;
    sh:targetClass ecopunk:TaxonEmbodiment ;
    sh:property [
        sh:path ecopunk:adultBodyLengthM ;
        sh:datatype xsd:double ;
        sh:minInclusive {L * 0.7:.5f} ;
        sh:maxInclusive {L * 1.35:.5f} ;
    ] ;
    sh:property [
        sh:path ecopunk:adultMassKg ;
        sh:datatype xsd:double ;
        sh:minInclusive {mass * 0.4:.8f} ;
        sh:maxInclusive {mass * 2.5:.8f} ;
    ] .
"""
    charter = scaffold.render_custodianship_charter_n3(slug, "biosphere", f"{spec['title']} ({spec['binomial']})")
    return {
        "index.n3": index,
        "taxon.n3": taxon,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": charter,
    }


def emit_plenum(spec, build: Build) -> dict:
    plenum = scaffold.render_plenum_manifest(
        spec["slug"],
        "biosphere",
        "fauna",
        f"{spec['title']} ({spec['binomial']})",
        mass_kg=spec["mass_kg"],
        joint_count=len(build.joints),
    )
    amin, amax = build.aabb_min, build.aabb_max
    span = max(amax[0] - amin[0], amax[1] - amin[1], amax[2] - amin[2], spec["length_m"])
    plenum["spatial_topology"]["aabb_min_m"] = [round(amin[0], 5), 0.0, round(amin[2], 5)]
    plenum["spatial_topology"]["aabb_max_m"] = [round(amax[0], 5), round(amax[1], 5), round(amax[2], 5)]
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 5)
    clips = clip_names(spec)
    plenum["kinematics_animation"]["state_graph"] = {
        "default_clip": clips[0],
        "clips": {
            clips[0]: {"duration_s": 1.2, "looping": True, "stride_m": 0.0},
            clips[1]: {"duration_s": 0.8, "looping": True, "stride_m": round(spec["length_m"] * 0.35, 5)},
            clips[2]: {"duration_s": 1.0, "looping": True, "stride_m": 0.0},
            clips[3]: {"duration_s": 0.6, "looping": False, "stride_m": 0.0},
        },
    }
    plenum["kinematics_animation"]["morph_targets"] = [
        "morph_AbdomenRespirationPulse",
        "morph_MandibleGape",
    ]
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": "trigger_buzz_pollination", "shape": "sphere", "radius_m": 0.4, "kind": "flower_visit"},
        {"id": "trigger_myrmecochory_seed_carry", "shape": "sphere", "radius_m": 0.15, "kind": "seed_carry"},
        {"id": "trigger_eucalypt_canopy_alighting", "shape": "sphere", "radius_m": 1.5, "kind": "perch"},
        {"id": "trigger_nonviolent_alert_retreat", "shape": "sphere", "radius_m": 0.8, "kind": "yield"},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{spec['slug']}-cue.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["note"] = spec["cue"]
    plenum["sensory_spectral_acoustic"]["non_visual_stimuli"]["m64_entry"] = f"dist/{spec['slug']}-substrate.m64"
    plenum["persistence_provenance"]["diagnostic_face"] = spec["face"]
    return plenum


def emit_readme(spec) -> str:
    return f"""# {spec["title"]}

**{spec["binomial"]}** — standalone eco-intent organism twin ({spec["order"]}, {spec["family"]}).

{spec["face"].capitalize()}. Adult body length {spec["length_m"]} m from the published Australian handbook midpoint used for rigging. Tarsi rest on y = 0. The model is the living insect only.

Articulated hexapod: head, antennae, mandibles, and coxa-femur-tibia-tarsus on six legs. {"Hymenopteran forewings and hindwings are separate hinged leaves." if spec["kind"] == "bee" else ""}{"Elytra are hinged covers with membranous hindwings beneath." if spec["kind"] == "beetle" else ""}{"Worker has a petiole and no wings." if spec["kind"] == "ant" else ""}{"Nasute soldier. The cathedral mound is constructed earth and is not baked into this organism." if spec["kind"] == "termite" else ""}

Clips: {", ".join(clip_names(spec))}.
Triggers: buzz pollination, myrmecochory seed carry, eucalypt canopy alighting, non-violent alert retreat.
Audio: {spec["cue"]}.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(spec) -> str:
    text = scaffold.render_manifest_yaml(spec["slug"], "biosphere", f"{spec['title']} ({spec['binomial']})")
    return text.replace(
        'L0: "continuum_contact_ground_or_plinth_m64"',
        'L0: "tarsal_contact_ground_and_substrate_m64"',
    )


def write_sources(spec, build: Build) -> Path:
    slug = spec["slug"]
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
    (root / "source" / f"{slug}.vibe").write_text(emit_vibe(spec, build), encoding="utf-8")
    (root / "source" / "actuation.vibe").write_text(emit_actuation(spec), encoding="utf-8")
    for name, text in emit_ontology(spec).items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(json.dumps(emit_plenum(spec, build), indent=2) + "\n", encoding="utf-8")
    claims = scaffold.render_claims(slug, PACKET)
    claims["title"] = f"{spec['title']} ({spec['binomial']})"
    claims["geometry_note"] = (
        "Authored hexapod from handbook midpoint dimensions. Not a scan of a collected specimen and not a residential coordinate."
    )
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(emit_manifest(spec), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(spec), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "biosphere",
        "asset_kind": "fauna",
        "work_packet": PACKET,
        "entity_iri": f"https://ecopunk.org/entity/taxa/{slug}",
        "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
        "fiction": False,
    }
    (root / "synth.project.json").write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")
    return root


def run_cmd(args, timeout):
    print(">", " ".join(str(item) for item in args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-6000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1600:])


def _crc32c(data: bytes) -> int:
    # Castagnoli, reflected. Matches qualia container_10d::crc32c ("123456789" -> 0xE3069283).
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


def transplant_part_colors(dist: Path, slug: str) -> None:
    """Copy assembly vertex colors onto the produced meshes.

    compile_10d_pbr samples one albedo, so the preview was a single thorax tint
    and metasomal bands disappeared. The assembly container still has per-part
    SurfaceReading in the same vertex order. Payload length is unchanged, so
    SKL2, EONT, UV01, and MAT1 stay put.
    """
    donor_path = dist / "_part-colors.10d"
    donor = donor_path.read_bytes()
    _drow, colors = _surface_slice(donor)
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
        raw[start: start + len(colors)] = colors
        struct.pack_into("<I", raw, row["base"] + 20, _crc32c(colors))
        _reseal_10d(raw)
        path.write_bytes(raw)
        patched += 1
    if patched < 1:
        raise RuntimeError(f"{slug} part-color transplant matched no mesh")
    pbr = dist / f"{slug}-pbr.10d"
    if pbr.is_file():
        try:
            _prow, preview = _surface_slice(pbr.read_bytes())
        except RuntimeError:
            preview = b""
        if len(preview) == len(colors) and preview != colors:
            raise RuntimeError(f"{slug} preview surface colors were not replaced")
    donor_path.unlink()


def install_export(spec, export_dir: Path, hmc_path: Path) -> None:
    slug = spec["slug"]
    dist = ECO / slug / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    dist.mkdir(parents=True)
    if export_dir.is_dir():
        for path in export_dir.rglob("*"):
            if not path.is_file():
                continue
            target = dist / path.relative_to(export_dir)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
    hmc_target = dist / f"{slug}.hmc"
    if hmc_path.is_file():
        shutil.copy2(hmc_path, hmc_target)
    if not hmc_target.is_file():
        raise RuntimeError(f"missing hmc for {slug}")


def compile_q42(spec, run_dir: Path) -> None:
    slug = spec["slug"]
    root = ECO / slug
    for source_name, out_name in (("index.n3", "index.q42"), ("taxon.n3", "taxon.q42")):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def _decode_cbor_sha256(raw: bytes, at: int) -> tuple[bytes, int]:
    # ciborium emits Vec<u8> as a 32-element unsigned array, not a byte string.
    if raw[at:at + 2] != b"\x98\x20":
        raise RuntimeError("sha256 is not a 32-element CBOR array")
    pos = at + 2
    out = bytearray()
    for _ in range(32):
        marker = raw[pos]
        if marker < 24:
            out.append(marker)
            pos += 1
        elif marker == 0x18:
            out.append(raw[pos + 1])
            pos += 2
        else:
            raise RuntimeError("sha256 element is not a byte")
    return bytes(out), pos


def _encode_cbor_sha256(digest: bytes) -> bytes:
    if len(digest) != 32:
        raise RuntimeError("sha256 length")
    parts = [b"\x98\x20"]
    for byte in digest:
        if byte < 24:
            parts.append(bytes((byte,)))
        else:
            parts.append(bytes((0x18, byte)))
    return b"".join(parts)


def splice_hmc_payloads(hmc_path: Path, replacements: list[tuple[bytes, bytes]]) -> None:
    """Keep HMC entry bytes equal to the transplanted .10d files.

    Color transplant rewrites SurfaceReading in place. Preview --hmc refuses
    the asset unless that exact byte string is still the indexed payload.
    """
    data = bytearray(hmc_path.read_bytes())
    if data[:4] != b"QBDL":
        raise RuntimeError(f"{hmc_path.name} magic is not QBDL")
    index_off, index_len, total = struct.unpack_from("<QQQ", data, 12)
    if total != len(data) or index_off + index_len != len(data):
        raise RuntimeError(f"{hmc_path.name} index is outside the file")
    index = bytearray(data[index_off:index_off + index_len])
    for old, new in replacements:
        if len(old) != len(new) or old == new:
            raise RuntimeError("transplanted payload length changed")
        start = 0
        found = 0
        while start < index_off:
            i = data.find(old, start, index_off)
            if i < 0:
                break
            data[i:i + len(old)] = new
            found += 1
            start = i + len(old)
        if found < 1:
            raise RuntimeError(f"{hmc_path.name} missing transplanted payload")
        old_sha = hashlib.sha256(old).digest()
        new_sha = hashlib.sha256(new).digest()
        encoded = _encode_cbor_sha256(new_sha)
        pos = 0
        updated = 0
        while True:
            marker = index.find(b"fsha256", pos)
            if marker < 0:
                break
            digest, end = _decode_cbor_sha256(index, marker + len(b"fsha256"))
            if digest == old_sha:
                index[marker + len(b"fsha256"):end] = encoded
                updated += 1
                pos = marker + len(b"fsha256") + len(encoded)
            else:
                pos = end
        if updated < 1:
            raise RuntimeError(f"{hmc_path.name} index missing payload digest")
    _write_hmc(hmc_path, bytearray(data[:index_off] + index), len(index))


def _cbor_uint(value: int) -> bytes:
    if value < 24:
        return bytes((value,))
    if value < 256:
        return bytes((0x18, value))
    if value < 65536:
        return bytes((0x19,)) + value.to_bytes(2, "big")
    if value < 2**32:
        return bytes((0x1A,)) + value.to_bytes(4, "big")
    return bytes((0x1B,)) + value.to_bytes(8, "big")


def _cbor_text(text: str) -> bytes:
    raw = text.encode("utf-8")
    if len(raw) < 24:
        return bytes((0x60 + len(raw),)) + raw
    if len(raw) < 256:
        return bytes((0x78, len(raw))) + raw
    raise RuntimeError("cbor text too long")


def _read_cbor_uint(raw: bytes, at: int) -> tuple[int, int]:
    marker = raw[at]
    if marker < 24:
        return marker, at + 1
    if marker == 0x18:
        return raw[at + 1], at + 2
    if marker == 0x19:
        return int.from_bytes(raw[at + 1:at + 3], "big"), at + 3
    if marker == 0x1A:
        return int.from_bytes(raw[at + 1:at + 5], "big"), at + 5
    if marker == 0x1B:
        return int.from_bytes(raw[at + 1:at + 9], "big"), at + 9
    raise RuntimeError("cbor integer")


def _split_cbor_array(index: bytes) -> tuple[int, bytes]:
    if 0x80 <= index[0] <= 0x97:
        return index[0] - 0x80, index[1:]
    if index[0] == 0x98:
        return index[1], index[2:]
    if index[0] == 0x99:
        return int.from_bytes(index[1:3], "big"), index[3:]
    raise RuntimeError("hmc index is not a CBOR array")


def _pack_cbor_array(count: int, body: bytes) -> bytes:
    if count < 24:
        return bytes((0x80 + count,)) + body
    if count < 256:
        return bytes((0x98, count)) + body
    return b"\x99" + count.to_bytes(2, "big") + body


def _encode_bundle_entry(key: str, kind: str, offset: int, length: int, digest: bytes) -> bytes:
    return (
        bytes((0xA5,))
        + _cbor_text("key") + _cbor_text(key)
        + _cbor_text("kind") + _cbor_text(kind)
        + _cbor_text("offset") + _cbor_uint(offset)
        + _cbor_text("length") + _cbor_uint(length)
        + _cbor_text("sha256") + _encode_cbor_sha256(digest)
    )


def _write_hmc(path: Path, data: bytearray, index_len: int) -> None:
    struct.pack_into("<Q", data, 20, index_len)
    struct.pack_into("<Q", data, 28, len(data))
    data[36:40] = b"\x00\x00\x00\x00"
    struct.pack_into("<I", data, 36, _crc32c(bytes(data)))
    path.write_bytes(data)


def attach_preview_textures(dist: Path, slug: str) -> None:
    """Preview --hmc resolves MAT1 images at textures/sha256/<digest>, not outputs/*.png."""
    hmc_path = dist / f"{slug}.hmc"
    asset = (dist / f"{slug}-pbr.10d").read_bytes()
    data = bytearray(hmc_path.read_bytes())
    index_off, index_len, total = struct.unpack_from("<QQQ", data, 12)
    if total != len(data) or index_off + index_len != len(data):
        raise RuntimeError(f"{slug} hmc index moved")
    index = bytes(data[index_off:index_off + index_len])
    count, body = _split_cbor_array(index)
    spans = []
    pos = 0
    while True:
        marker = index.find(b"foffset", pos)
        if marker < 0:
            break
        offset, nxt = _read_cbor_uint(index, marker + len(b"foffset"))
        length_at = index.find(b"flength", nxt)
        length, pos = _read_cbor_uint(index, length_at + len(b"flength"))
        spans.append(offset + length)
    cursor = (max(spans) + 4095) & ~4095
    additions = []
    for path in sorted(dist.glob("*.png")):
        payload = path.read_bytes()
        digest = hashlib.sha256(payload).digest()
        if digest not in asset:
            continue
        key = "textures/sha256/" + digest.hex()
        if key.encode("utf-8") in index:
            continue
        if cursor < index_off:
            cursor = index_off
        additions.append((key, cursor, payload, digest))
        cursor = (cursor + len(payload) + 4095) & ~4095
    if not additions:
        return
    out = bytearray(data[:index_off])
    extra = bytearray()
    for key, offset, payload, digest in additions:
        if len(out) > offset:
            raise RuntimeError(f"{slug} texture offset collides")
        out.extend(b"\x00" * (offset - len(out)))
        out.extend(payload)
        extra.extend(_encode_bundle_entry(key, "image/png", offset, len(payload), digest))
    new_index_off = (len(out) + 4095) & ~4095
    out.extend(b"\x00" * (new_index_off - len(out)))
    new_index = _pack_cbor_array(count + len(additions), body + bytes(extra))
    out.extend(new_index)
    struct.pack_into("<I", out, 8, count + len(additions))
    struct.pack_into("<Q", out, 12, new_index_off)
    _write_hmc(hmc_path, out, len(new_index))


def sync_transplanted_hmc(dist: Path, slug: str, before: dict[Path, bytes]) -> None:
    replacements = []
    seen = set()
    for path, old in before.items():
        if path.name == "_part-colors.10d" or not path.is_file():
            continue
        new = path.read_bytes()
        if new == old:
            continue
        digest = hashlib.sha256(old).digest()
        if digest in seen:
            continue
        seen.add(digest)
        replacements.append((old, new))
    if not replacements:
        raise RuntimeError(f"{slug} color transplant did not change a mesh")
    hmc_path = dist / f"{slug}.hmc"
    splice_hmc_payloads(hmc_path, replacements)
    attach_preview_textures(dist, slug)
    asset = (dist / f"{slug}-pbr.10d").read_bytes()
    if asset not in hmc_path.read_bytes():
        raise RuntimeError(f"{slug} hmc does not contain the preview mesh")


def preview_model(spec, run_dir: Path) -> None:
    slug = spec["slug"]
    root = ECO / slug
    asset = root / "dist" / f"{slug}.10d"
    out = run_dir / "preview"
    run_cmd(
        [str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)],
        timeout=420,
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
        if not (previews / name).is_file():
            fallback = root / "dist" / name
            if fallback.is_file():
                shutil.copy2(fallback, previews / name)
    receipt = previews / "review-receipt.json"
    doc = {}
    if receipt.is_file():
        try:
            doc = json.loads(receipt.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            doc = {}
    doc["work_packet"] = PACKET
    doc["slug"] = slug
    doc["inspected_by_generator"] = False
    receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(spec) -> None:
    build = build_model(spec)
    root = write_sources(spec, build)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw17-{spec['slug']}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc = run_dir / f"{spec['slug']}.hmc"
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
            str(root / "source" / f"{spec['slug']}.vibe"),
            "--input",
            "actuation.vibe",
            "vibe",
            str(root / "source" / "actuation.vibe"),
            "--out",
            str(hmc),
            "--export-dir",
            str(export_dir),
        ],
        timeout=700,
    )
    install_export(spec, export_dir, hmc)
    dist = ECO / spec["slug"] / "dist"
    before = {path: path.read_bytes() for path in dist.rglob("*.10d")}
    transplant_part_colors(dist, spec["slug"])
    sync_transplanted_hmc(dist, spec["slug"], before)
    compile_q42(spec, run_dir)
    preview_model(spec, run_dir)
    print(
        f"installed {root} joints={len(build.joints)} parts={len(build.parts)} "
        f"aabb={build.aabb_min}->{build.aabb_max}",
        flush=True,
    )


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-17 bee, beetle, ant, and termite repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file() and not args.sources_only:
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [spec for spec in species_table() if not selected or spec["slug"] in selected]
    if selected and len(models) != len(selected):
        print("unknown slug in --only")
        return 1
    failures = []
    for spec in models:
        print(f"== {spec['slug']}", flush=True)
        try:
            if args.sources_only:
                build = build_model(spec)
                write_sources(spec, build)
                print(
                    f"sources {spec['slug']} parts={len(build.parts)} joints={len(build.joints)} "
                    f"y0={build.aabb_min[1]} span_y={build.aabb_max[1]:.5f}",
                    flush=True,
                )
            else:
                produce_model(spec)
        except Exception as exc:  # noqa: BLE001 — report and continue the batch
            failures.append(f"{spec['slug']}: {exc}")
            print(f"FAIL {spec['slug']}: {exc}", flush=True)
    if failures:
        print("FAILURES")
        for line in failures:
            print(line)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
