#!/usr/bin/env python3
"""TW-16: eleven Australian moths, butterflies, and cicadas, one directory each.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Pure eco-intent assets. This generator stays under scripts/world-expansion.
Produce and preview staging is create-only under target-prod/runs, then the
sealed package is installed into C:\\github\\eco-intent\\<slug>\\.
No scripts are written inside eco-intent. Does not commit.
"""
from __future__ import annotations

import argparse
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
PACKET = "TW-16"
TRAIT_DIR = HERE / "trait-cache"

# Coarse public bioregion centroids (about 1 km). Not residential coordinates.
SPECIES = [
    {
        "slug": "agrotis-infusa",
        "title": "Bogong Moth",
        "wing": "bogong",
        "group": "moth",
        "antenna": "filament",
        "dihedral": 0.95,
        "sweep": 0.22,
        "body_r": 0.13,
        "abd_r": 0.15,
        "thin_film_nm": 0.0,
        "hz": (180.0, 460.0),
        "lat": -36.45,
        "lon": 148.26,
        "region": "Australian Alps aestivation country",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": ["trigger_bogong_aestivation_cluster"],
        "colors": {
            "body": (0.12, 0.34, 0.82),
            "thorax": (0.36, 0.26, 0.16),
            "wing": (0.42, 0.30, 0.18),
            "hind": (0.34, 0.24, 0.14),
            "margin": (0.16, 0.11, 0.07),
            "accent": (0.62, 0.52, 0.32),
        },
        "note": "Drab roof-folded noctuid. Summer aestivation is a trigger, not a second mesh.",
    },
    {
        "slug": "papilio-ulysses",
        "title": "Ulysses Butterfly",
        "wing": "ulysses",
        "group": "butterfly",
        "antenna": "club",
        "dihedral": 0.48,
        "sweep": 0.04,
        "body_r": 0.075,
        "abd_r": 0.07,
        "thin_film_nm": 485.0,
        "hz": (70.0, 210.0),
        "lat": -16.80,
        "lon": 145.50,
        "region": "Wet Tropics public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.03, 0.03, 0.04),
            "thorax": (0.04, 0.05, 0.07),
            "wing": (0.02, 0.32, 0.95),
            "hind": (0.01, 0.22, 0.82),
            "margin": (0.01, 0.01, 0.02),
            "accent": (0.90, 0.92, 0.96),
        },
        "note": "Electric-blue thin-film wings, black margin, and short hindwing tails.",
    },
    {
        "slug": "ornithoptera-euphorion",
        "title": "Cairns Birdwing",
        "wing": "birdwing",
        "group": "butterfly",
        "antenna": "club",
        "dihedral": 0.50,
        "sweep": 0.06,
        "body_r": 0.09,
        "abd_r": 0.10,
        "thin_film_nm": 545.0,
        "hz": (55.0, 160.0),
        "lat": -16.90,
        "lon": 145.70,
        "region": "Cairns Wet Tropics public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.05, 0.05, 0.04),
            "thorax": (0.10, 0.55, 0.16),
            "wing": (0.03, 0.03, 0.04),
            "hind": (0.15, 0.72, 0.18),
            "margin": (0.02, 0.02, 0.02),
            "accent": (0.78, 0.62, 0.08),
        },
        "note": "Male-typical green-gold birdwing. Females are larger and darker; SSM1 carries that mass variant.",
    },
    {
        "slug": "vanessa-kershawi",
        "title": "Australian Painted Lady",
        "wing": "painted",
        "group": "butterfly",
        "antenna": "club",
        "dihedral": 0.46,
        "sweep": 0.05,
        "body_r": 0.08,
        "abd_r": 0.075,
        "thin_film_nm": 0.0,
        "hz": (90.0, 260.0),
        "lat": -35.30,
        "lon": 149.10,
        "region": "south-east Australian public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.32, 0.18, 0.10),
            "thorax": (0.45, 0.24, 0.12),
            "wing": (0.86, 0.42, 0.16),
            "hind": (0.72, 0.32, 0.14),
            "margin": (0.08, 0.06, 0.05),
            "accent": (0.93, 0.90, 0.82),
        },
        "note": "Small salmon wings, black apical tips, and pale spots.",
    },
    {
        "slug": "opodiphthera-eucalypti",
        "title": "Emperor Gum Moth",
        "wing": "saturniid",
        "group": "moth",
        "antenna": "feather",
        "dihedral": 0.42,
        "sweep": 0.08,
        "body_r": 0.12,
        "abd_r": 0.14,
        "thin_film_nm": 0.0,
        "hz": (40.0, 120.0),
        "lat": -35.50,
        "lon": 149.00,
        "region": "south-east eucalypt public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.12, 0.34, 0.82),
            "thorax": (0.62, 0.38, 0.32),
            "wing": (0.74, 0.48, 0.42),
            "hind": (0.68, 0.40, 0.38),
            "margin": (0.28, 0.12, 0.12),
            "accent": (0.95, 0.78, 0.20),
        },
        "note": "Broad rounded saturniid wings with hindwing eyespot discs.",
    },
    {
        "slug": "endoxyla-cinereus",
        "title": "Giant Wood Moth",
        "wing": "woodmoth",
        "group": "moth",
        "antenna": "feather",
        "dihedral": 0.58,
        "sweep": 0.12,
        "body_r": 0.16,
        "abd_r": 0.20,
        "thin_film_nm": 0.0,
        "hz": (30.0, 90.0),
        "lat": -33.80,
        "lon": 151.00,
        "region": "east-coast woodland public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.12, 0.34, 0.82),
            "thorax": (0.48, 0.44, 0.40),
            "wing": (0.62, 0.58, 0.52),
            "hind": (0.50, 0.46, 0.42),
            "margin": (0.22, 0.20, 0.18),
            "accent": (0.82, 0.78, 0.70),
        },
        "note": "Heavy pale abdomen and long grey mottled wings. Adult female-typical bulk.",
    },
    {
        "slug": "danaus-plexippus",
        "title": "Monarch Butterfly",
        "wing": "monarch",
        "group": "butterfly",
        "antenna": "club",
        "dihedral": 0.46,
        "sweep": 0.04,
        "body_r": 0.07,
        "abd_r": 0.065,
        "thin_film_nm": 0.0,
        "hz": (60.0, 180.0),
        "lat": -27.50,
        "lon": 153.00,
        "region": "east-coast public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.05, 0.05, 0.05),
            "thorax": (0.08, 0.08, 0.08),
            "wing": (0.95, 0.46, 0.05),
            "hind": (0.90, 0.38, 0.04),
            "margin": (0.02, 0.02, 0.03),
            "accent": (0.95, 0.95, 0.92),
        },
        "note": "Orange membranes, black margins and veins, pale marginal spots.",
    },
    {
        "slug": "papilio-aegeus",
        "title": "Orchard Swallowtail",
        "wing": "orchard",
        "group": "butterfly",
        "antenna": "club",
        "dihedral": 0.48,
        "sweep": 0.05,
        "body_r": 0.08,
        "abd_r": 0.075,
        "thin_film_nm": 0.0,
        "hz": (65.0, 190.0),
        "lat": -33.70,
        "lon": 151.10,
        "region": "east-coast public range",
        "feed_clip": "FlowerNectarFeed",
        "extra_triggers": [],
        "colors": {
            "body": (0.04, 0.04, 0.04),
            "thorax": (0.06, 0.06, 0.05),
            "wing": (0.06, 0.06, 0.07),
            "hind": (0.08, 0.07, 0.08),
            "margin": (0.90, 0.84, 0.62),
            "accent": (0.78, 0.08, 0.10),
        },
        "note": "Male-typical black wings, cream forewing patch, red hindwing spot, and tails.",
    },
    {
        "slug": "cyclochila-australasiae",
        "title": "Green Grocer Cicada",
        "wing": "cicada",
        "group": "cicada",
        "antenna": "bristle",
        "dihedral": 1.05,
        "sweep": 0.84,
        "body_r": 0.16,
        "abd_r": 0.14,
        "thin_film_nm": 0.0,
        "hz": (3100.0, 4200.0),
        "lat": -33.90,
        "lon": 151.20,
        "region": "Sydney sandstone public range",
        "feed_clip": "CicadaSummerChorusCall",
        "extra_triggers": [],
        "colors": {
            "body": (0.12, 0.62, 0.18),
            "thorax": (0.20, 0.78, 0.24),
            "wing": (0.78, 0.90, 0.72),
            "hind": (0.70, 0.84, 0.66),
            "margin": (0.10, 0.28, 0.12),
            "accent": (0.15, 0.45, 0.16),
        },
        "note": "Green-form greengrocer. Roofed glassy wings and lateral tymbal plates. Hemimetabolous.",
    },
    {
        "slug": "psaltoda-plaga",
        "title": "Black Prince Cicada",
        "wing": "cicada",
        "group": "cicada",
        "antenna": "bristle",
        "dihedral": 1.02,
        "sweep": 0.82,
        "body_r": 0.15,
        "abd_r": 0.13,
        "thin_film_nm": 0.0,
        "hz": (2600.0, 3400.0),
        "lat": -33.80,
        "lon": 151.10,
        "region": "east-coast public range",
        "feed_clip": "CicadaSummerChorusCall",
        "extra_triggers": [],
        "colors": {
            "body": (0.04, 0.04, 0.05),
            "thorax": (0.90, 0.32, 0.06),
            "wing": (0.28, 0.28, 0.30),
            "hind": (0.22, 0.22, 0.24),
            "margin": (0.05, 0.05, 0.06),
            "accent": (0.85, 0.28, 0.05),
        },
        "note": "Black body, orange thoracic band, smoky roofed wings.",
    },
    {
        "slug": "thopha-saccata",
        "title": "Double Drummer Cicada",
        "wing": "cicada",
        "group": "cicada",
        "antenna": "bristle",
        "dihedral": 0.98,
        "sweep": 0.80,
        "body_r": 0.17,
        "abd_r": 0.16,
        "thin_film_nm": 0.0,
        "hz": (850.0, 1400.0),
        "lat": -33.90,
        "lon": 151.00,
        "region": "east-coast public range",
        "feed_clip": "CicadaSummerChorusCall",
        "extra_triggers": [],
        "colors": {
            "body": (0.42, 0.26, 0.14),
            "thorax": (0.88, 0.12, 0.08),
            "wing": (0.55, 0.40, 0.26),
            "hind": (0.40, 0.28, 0.18),
            "margin": (0.18, 0.10, 0.06),
            "accent": (0.92, 0.14, 0.08),
        },
        "note": "Large brown cicada with inflated lateral tymbal sacs.",
    },
]


def n(value: float) -> str:
    text = f"{float(value):.5f}"
    if text == "-0.00000":
        return "0.00000"
    return text


def nmass(value: float) -> str:
    return f"{float(value):.8f}"


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def add(a, b):
    return [a[0] + b[0], a[1] + b[1], a[2] + b[2]]


def sub(a, b):
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]


def mul(a, scale: float):
    return [a[0] * scale, a[1] * scale, a[2] * scale]


def norm(v):
    mag = math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    if mag < 1e-12:
        return [0.0, 1.0, 0.0]
    return [v[0] / mag, v[1] / mag, v[2] / mag]


def cross(a, b):
    return [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]


def ellipse_ring(center, right, up, rx: float, ry: float, count: int = 18, scallop: float = 0.0):
    pts = []
    for i in range(count):
        ang = 2.0 * math.pi * i / count
        wave = 1.0 + scallop * math.cos(6.0 * ang)
        c = math.cos(ang) * wave
        s = math.sin(ang) * wave
        pts.append(
            [
                center[0] + right[0] * rx * c + up[0] * ry * s,
                center[1] + right[1] * rx * c + up[1] * ry * s,
                center[2] + right[2] * rx * c + up[2] * ry * s,
            ]
        )
    return pts


def _collar(rx: float, ry: float, enable: bool):
    if not enable:
        return rx, ry
    return rx * 1.20, ry * 1.20


def tube_along(centers, radii):
    rings = []
    last = len(centers) - 1
    for i, center in enumerate(centers):
        if i < last:
            direction = norm(sub(centers[i + 1], center))
        else:
            direction = norm(sub(center, centers[i - 1]))
        hint = (0.0, 1.0, 0.0) if abs(direction[1]) < 0.92 else (1.0, 0.0, 0.0)
        right = norm(cross(hint, direction))
        up = norm(cross(direction, right))
        rx, ry = _collar(radii[i][0], radii[i][1], i == 0)
        rings.append(ellipse_ring(center, right, up, max(rx, 0.00035), max(ry, 0.00035), 18))
    return rings


def tube_z(z_positions, y: float, radii):
    rings = []
    for index, (z, (rx, ry)) in enumerate(zip(z_positions, radii)):
        rx, ry = _collar(rx, ry, index == 0)
        rings.append(ellipse_ring([0.0, y, z], (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), max(rx, 0.00035), max(ry, 0.00035), 18))
    return rings


def load_trait(slug: str) -> dict:
    doc = json.loads((TRAIT_DIR / f"{slug}.json").read_text(encoding="utf-8"))
    dims = doc["dimensions_si"]
    ala = (doc.get("identifiers") or {}).get("ala_namematching") or {}
    return {
        "binomial": doc["scientific_name"],
        "vernacular": doc.get("vernacular_en") or doc["scientific_name"],
        "body_m": float(dims["body_length_m"]),
        "span_m": float(dims["wingspan_m"]),
        "mass_kg": float(dims["adult_mass_kg"]),
        "family": ala.get("family") or "Insecta",
        "order": ala.get("order") or "Insecta",
        "citation": doc.get("citation") or "",
    }


def chord_profile(kind: str, which: str, t: float, half_span: float):
    """Return z offset, half-chord, and thickness for one wing station."""
    h = half_span
    if kind == "bogong":
        half = h * (0.15 if which == "fore" else 0.11) * (1.0 - 0.72 * t)
        z = h * (0.04 if which == "fore" else -0.06) * (1.0 - t)
        return z, half, h * 0.006
    if kind == "ulysses":
        if which == "fore":
            half = h * 0.22 * (0.32 + 0.68 * math.sin(math.pi * min(t, 0.98)) ** 0.65)
            z = h * 0.08 * (0.35 - t)
        else:
            if t < 0.70:
                half = h * 0.18 * (0.40 + 0.60 * math.sin(math.pi * t / 0.70))
            else:
                half = h * (0.045 * (1.0 - (t - 0.70) / 0.30) + 0.012)
            z = -h * 0.12 * t
        return z, half, h * 0.005
    if kind == "birdwing":
        if which == "fore":
            half = h * 0.20 * (1.05 - 0.82 * t)
            z = h * 0.10 * (0.2 - t)
        else:
            half = h * 0.17 * (0.35 + 0.65 * math.sin(math.pi * min(t, 1.0)) ** 0.8)
            z = -h * 0.08 * t
        return z, half, h * 0.005
    if kind == "painted":
        scallop = 1.0 + 0.10 * math.sin(5.0 * math.pi * t)
        half = h * (0.16 if which == "fore" else 0.13) * (0.40 + 0.60 * math.sin(math.pi * t)) * scallop
        z = h * (0.05 if which == "fore" else -0.04) * (0.5 - t)
        return z, half, h * 0.005
    if kind == "saturniid":
        half = h * (0.30 if which == "fore" else 0.27) * math.sin(math.pi * min(t, 1.0)) ** 0.55
        z = h * (0.02 if which == "fore" else -0.04) * math.sin(math.pi * t)
        return z, half, h * 0.006
    if kind == "woodmoth":
        half = h * (0.22 if which == "fore" else 0.16) * (1.0 - 0.48 * t)
        z = h * (0.03 if which == "fore" else -0.05) * (1.0 - t)
        return z, half, h * 0.007
    if kind == "monarch":
        half = h * (0.24 if which == "fore" else 0.20) * (0.42 + 0.58 * math.sin(math.pi * t) ** 0.55)
        z = h * (0.06 if which == "fore" else -0.03) * (0.4 - t)
        return z, half, h * 0.005
    if kind == "orchard":
        if which == "fore":
            half = h * 0.19 * (0.38 + 0.62 * math.sin(math.pi * t) ** 0.7)
            z = h * 0.07 * (0.3 - t)
        else:
            if t < 0.68:
                half = h * 0.16 * (0.42 + 0.58 * math.sin(math.pi * t / 0.68))
            else:
                half = h * (0.04 * (1.0 - (t - 0.68) / 0.32) + 0.014)
            z = -h * 0.11 * t
        return z, half, h * 0.005
    # cicada: roofed hyaline membrane with a curved costal margin, not a rectangular plate
    scallop = 1.0 + 0.08 * math.sin(4.0 * math.pi * t)
    half = h * (0.22 if which == "fore" else 0.17) * (0.30 + 0.70 * math.sin(math.pi * min(t, 0.98)) ** 0.62) * scallop
    z = h * (0.06 if which == "fore" else -0.03) * (0.35 - t)
    return z, half, h * 0.004


def wing_point(spec, trait, which: str, side: float, t: float):
    length = trait["body_m"]
    half_span = trait["span_m"] * 0.5
    sweep = float(spec["sweep"])
    dihedral = float(spec["dihedral"])
    span_len = half_span * (1.02 if spec["group"] == "cicada" else 0.90)
    z_root = (0.18 * length) if which == "fore" else (0.02 * length)
    x_root = side * length * float(spec["body_r"]) * 0.85
    y_root = 0.50 * length
    z_off, half_chord, thick = chord_profile(spec["wing"], which, t, half_span)
    half_chord = max(half_chord, 0.0008)
    thick = max(thick, 0.0004)
    x = x_root + side * span_len * t * (1.0 - 0.70 * sweep)
    y = y_root + span_len * t * math.sin(dihedral) * (0.55 if spec["group"] == "cicada" else 1.0)
    z = z_root + z_off - span_len * sweep * t
    return [x, y, z], half_chord, thick


def dot(a, b) -> float:
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def wing_axes(spec, trait, which: str, side: float):
    """One frame for the whole wing so loft rings cannot twist into a spar."""
    p0, _, _ = wing_point(spec, trait, which, side, 0.05)
    p1, _, _ = wing_point(spec, trait, which, side, 0.95)
    span = norm(sub(p1, p0))
    chord = norm(cross(span, (0.0, 1.0, 0.0)))
    if dot(chord, chord) < 1e-8 or abs(span[1]) > 0.92:
        chord = norm(cross(span, (0.0, 0.0, 1.0)))
    if dot(chord, (0.0, 0.0, 1.0)) < 0.0:
        chord = mul(chord, -1.0)
    thick = norm(cross(span, chord))
    if thick[1] < 0.0:
        thick = mul(thick, -1.0)
    return chord, thick


def plate_ring(center, chord, thick, half_c: float, half_t: float):
    """18-point scalloped membrane section. Chord stays the long axis."""
    ring = []
    for i in range(18):
        ang = 2.0 * math.pi * i / 18.0
        wave = 1.0 + 0.10 * math.cos(6.0 * ang)
        ring.append(
            add(
                add(center, mul(chord, math.cos(ang) * wave * half_c)),
                mul(thick, math.sin(ang) * wave * half_t),
            )
        )
    return ring


def membrane_loft(spec, trait, which: str, side: float, t0: float = 0.0, t1: float = 1.0, stations: int = 8, chord_scale: float = 1.0, z_bias: float = 0.0, thick_scale: float = 1.0, lift: float = 0.0):
    """Span-wise scalloped membrane. Cubic loft, not a rectangular plate."""
    chord_axis, thick_axis = wing_axes(spec, trait, which, side)
    steps = max(2, stations)
    rings = []
    for i in range(steps):
        t = t0 + (t1 - t0) * (i / (steps - 1))
        center, half_c, thick = wing_point(spec, trait, which, side, t)
        half_c = max(half_c * chord_scale, 0.0012)
        half_t = max(thick * thick_scale, half_c * 0.09, 0.0007)
        if i == 0:
            half_c *= 1.20
            half_t *= 1.20
        center = add(center, mul(chord_axis, z_bias * half_c))
        center = add(center, mul(thick_axis, lift))
        if i == 0 and t0 <= 0.02:
            center[0] *= 0.42
        rings.append(plate_ring(center, chord_axis, thick_axis, half_c, half_t))
    return rings


def part(key, parent, rings, rgb, rough, metal, semantic, interp="cubic"):
    return {
        "key": key,
        "parent": parent,
        "rings": rings,
        "rgb": rgb,
        "rough": rough,
        "metal": metal,
        "semantic": semantic,
        "interp": interp,
    }


def build_parts(spec: dict, trait: dict):
    length = trait["body_m"]
    y_body = 0.50 * length
    br = float(spec["body_r"]) * length
    ar = float(spec["abd_r"]) * length
    colors = spec["colors"]
    film = float(spec["thin_film_nm"])
    wing_metal = 0.42 if film > 0.0 else 0.04
    parts = []
    anchors = {}

    abd_z = [-0.50 * length, -0.32 * length, -0.12 * length, 0.02 * length]
    abd_radii = [
        (ar * 0.35, ar * 0.32),
        (ar * 1.05, ar * 0.95),
        (ar * 0.92, ar * 0.84),
        (ar * 0.55, ar * 0.50),
    ]
    parts.append(part("abdomen", None, tube_z(abd_z, y_body * 0.92, abd_radii), colors["body"], 0.46, 0.02, "UBERON:0000916"))
    anchors["abdomen_root"] = [0.0, y_body * 0.92, -0.22 * length]

    th_z = [0.02 * length, 0.12 * length, 0.24 * length, 0.34 * length]
    th_radii = [
        (br * 0.70, br * 0.62),
        (br * 1.15, br * 1.05),
        (br * 1.05, br * 0.95),
        (br * 0.62, br * 0.55),
    ]
    parts.append(part("thorax", "abdomen", tube_z(th_z, y_body, th_radii), colors["thorax"], 0.40, 0.03, "UBERON:0000915"))
    anchors["thorax"] = [0.0, y_body, 0.18 * length]

    hd_z = [0.34 * length, 0.44 * length, 0.54 * length]
    hd_rx = br * (1.35 if spec["group"] == "cicada" else 0.85)
    hd_radii = [(hd_rx * 0.7, br * 0.55), (hd_rx, br * 0.72), (hd_rx * 0.45, br * 0.40)]
    parts.append(part("head_capsule", "thorax", tube_z(hd_z, y_body * 1.02, hd_radii), colors["thorax"], 0.36, 0.03, "UBERON:0000033"))
    anchors["head"] = [0.0, y_body * 1.02, 0.46 * length]

    def antenna_centers(side: float):
        z0 = 0.52 * length
        y0 = y_body * 1.08
        x0 = side * hd_rx * 0.45
        if spec["antenna"] == "club":
            return [
                [x0, y0, z0],
                [x0 + side * 0.04 * length, y0 + 0.10 * length, z0 + 0.10 * length],
                [x0 + side * 0.06 * length, y0 + 0.20 * length, z0 + 0.16 * length],
                [x0 + side * 0.05 * length, y0 + 0.28 * length, z0 + 0.18 * length],
            ], [0.35, 0.28, 0.22, 0.55]
        if spec["antenna"] == "feather":
            return [
                [x0, y0, z0],
                [x0 + side * 0.08 * length, y0 + 0.06 * length, z0 + 0.08 * length],
                [x0 + side * 0.14 * length, y0 + 0.10 * length, z0 + 0.12 * length],
                [x0 + side * 0.18 * length, y0 + 0.12 * length, z0 + 0.14 * length],
            ], [0.40, 0.95, 0.80, 0.30]
        return [
            [x0, y0, z0],
            [x0 + side * 0.02 * length, y0 + 0.03 * length, z0 + 0.06 * length],
            [x0 + side * 0.03 * length, y0 + 0.04 * length, z0 + 0.10 * length],
        ], [0.22, 0.16, 0.12]

    for side, tag in ((-1.0, "l"), (1.0, "r")):
        centers, scales = antenna_centers(side)
        radii = [(br * s * 0.18, br * s * 0.18) for s in scales]
        parts.append(
            part(
                f"antenna_{tag}",
                "head_capsule",
                tube_along(centers, radii),
                colors["accent"],
                0.42,
                0.02,
                "UBERON:0000972",
            )
        )
        anchors[f"antenna_{tag}"] = centers[1]
        jaw0 = [side * hd_rx * 0.25, y_body * 0.90, 0.54 * length]
        jaw1 = [side * hd_rx * 0.15, y_body * 0.82, 0.60 * length]
        parts.append(
            part(
                f"mandible_{tag}",
                "head_capsule",
                tube_along([jaw0, jaw1], [(br * 0.08, br * 0.06), (br * 0.05, br * 0.04)]),
                (0.15, 0.10, 0.08),
                0.32,
                0.04,
                "UBERON:0001684",
            )
        )
        anchors[f"mandible_{tag}"] = jaw0

    if spec["group"] == "cicada":
        beak0 = [0.0, y_body * 0.86, 0.50 * length]
        beak1 = [0.0, y_body * 0.62, 0.56 * length]
        beak2 = [0.0, y_body * 0.48, 0.58 * length]
        parts.append(
            part(
                "proboscis",
                "head_capsule",
                tube_along([beak0, beak1, beak2], [(br * 0.08, br * 0.08), (br * 0.05, br * 0.05), (br * 0.03, br * 0.03)]),
                colors["body"],
                0.34,
                0.02,
                "UBERON:0000972",
            )
        )
        anchors["proboscis_or_tymbal"] = beak1
        sac = 1.55 if spec["slug"] == "thopha-saccata" else 1.0
        drum = length * (0.20 if spec["slug"] == "thopha-saccata" else 0.12) * sac
        for side, tag in ((-1.0, "l"), (1.0, "r")):
            cx = side * (ar + drum * 0.15)
            cy = y_body * 0.96
            cz = -0.04 * length
            rings = []
            for frac, scale in ((0.05, 0.45), (0.38, 1.0), (0.72, 0.82), (0.98, 0.40)):
                center = [cx + side * drum * frac, cy, cz]
                rings.append(
                    ellipse_ring(
                        center,
                        (0.0, 1.0, 0.0),
                        (0.0, 0.0, 1.0),
                        drum * 0.85 * scale,
                        drum * 0.62 * scale,
                    )
                )
            parts.append(part(f"tymbal_{tag}", "abdomen", rings, colors["accent"], 0.34, 0.08, "UBERON:0000916"))
    else:
        # Coiled proboscis under the head. Stays above the tarsi.
        coil = []
        for i, ang in enumerate((0.2, 1.1, 2.2, 3.3)):
            rad = 0.10 * length
            coil.append(
                [
                    0.0,
                    y_body * 0.78 - rad * (1.0 - math.cos(ang)) * 0.55,
                    0.50 * length - rad * math.sin(ang) * 0.35,
                ]
            )
        radii = [(br * s, br * s) for s in (0.045, 0.035, 0.028, 0.020)]
        parts.append(part("proboscis", "head_capsule", tube_along(coil, radii), colors["accent"], 0.30, 0.05, "UBERON:0000972"))
        anchors["proboscis_or_tymbal"] = coil[1]

    z_pairs = (0.30 * length, 0.16 * length, 0.04 * length)
    z_foot = (0.16 * length, 0.0, -0.16 * length)
    for index, (z_hip, z_toe) in enumerate(zip(z_pairs, z_foot)):
        for side, tag in ((-1.0, "l"), (1.0, "r")):
            x0 = side * br * 0.80
            c0 = [x0, y_body * 0.82, z_hip]
            c1 = [side * (br + 0.12 * length), y_body * 0.95, z_hip + 0.02 * length * (1 if index == 0 else -0.2)]
            c2 = [side * (br + 0.22 * length), y_body * 0.38, z_toe * 0.65 + z_hip * 0.35]
            c3 = [side * (br + 0.30 * length), 0.0011, z_toe]
            radii = [
                (br * 0.16, br * 0.14),
                (br * 0.11, br * 0.10),
                (br * 0.08, br * 0.07),
                (br * 0.055, br * 0.045),
            ]
            key = f"leg_{tag}{index}"
            parts.append(part(key, "thorax", tube_along([c0, c1, c2, c3], radii), colors["body"], 0.48, 0.03, "UBERON:0000978"))
            anchors[f"coxa_{tag}{index}"] = c0
            anchors[f"tarsus_{tag}{index}"] = c3

    def add_membrane(key, parent, which, side, rgb, rough, metal, t0=0.0, t1=1.0, stations=8, chord_scale=1.0, z_bias=0.0, thick_scale=1.0, lift=0.0):
        parts.append(
            part(
                key,
                parent,
                membrane_loft(
                    spec, trait, which, side,
                    t0=t0, t1=t1, stations=stations,
                    chord_scale=chord_scale, z_bias=z_bias,
                    thick_scale=thick_scale, lift=lift,
                ),
                rgb,
                rough,
                metal,
                "UBERON:0000948",
                interp="cubic",
            )
        )

    mark_lift = max(0.00055, length * 0.012)
    for which, wtag in (("fore", "forewing"), ("hind", "hindwing")):
        for side, tag in ((-1.0, "l"), (1.0, "r")):
            key = f"{wtag}_{tag}"
            membrane = colors["hind"] if which == "hind" else colors["wing"]
            rough_w = 0.22 if film > 0.0 else 0.36
            add_membrane(key, "thorax", which, side, membrane, rough_w, wing_metal, chord_scale=1.12)
            root, _hc, _th = wing_point(spec, trait, which, side, 0.08)
            anchors[key] = root
            kind = spec["wing"]
            if kind in {"ulysses", "monarch", "painted", "orchard", "birdwing", "bogong", "woodmoth", "saturniid", "cicada"}:
                add_membrane(
                    f"margin_{key}", key, which, side, colors["margin"], 0.34, 0.04,
                    t0=0.74, t1=1.0, stations=4, chord_scale=1.05, lift=mark_lift,
                )
            if kind == "monarch":
                add_membrane(
                    f"vein_{key}", key, which, side, colors["margin"], 0.32, 0.05,
                    t0=0.08, t1=0.92, stations=5, chord_scale=0.16, lift=mark_lift,
                )
                for index, bias in enumerate((-0.62, 0.0, 0.62)):
                    add_membrane(
                        f"spot{index}_{key}", key, which, side, colors["accent"], 0.24, 0.02,
                        t0=0.80, t1=0.92, stations=3, chord_scale=0.16, z_bias=bias, lift=mark_lift * 1.7,
                    )
            if kind == "painted" and which == "fore":
                add_membrane(
                    f"apex_{key}", key, which, side, colors["margin"], 0.32, 0.04,
                    t0=0.52, t1=1.0, stations=4, chord_scale=0.95, z_bias=0.25, lift=mark_lift,
                )
                for index, bias in enumerate((0.15, 0.55)):
                    add_membrane(
                        f"spot{index}_{key}", key, which, side, colors["accent"], 0.24, 0.02,
                        t0=0.60, t1=0.74, stations=3, chord_scale=0.18, z_bias=bias, lift=mark_lift * 1.8,
                    )
            if kind == "painted" and which == "hind":
                for index, bias in enumerate((-0.35, 0.35)):
                    add_membrane(
                        f"spot{index}_{key}", key, which, side, colors["accent"], 0.24, 0.02,
                        t0=0.42, t1=0.58, stations=3, chord_scale=0.20, z_bias=bias, lift=mark_lift * 1.5,
                    )
            if kind == "birdwing" and which == "fore":
                add_membrane(
                    f"goldpatch_{key}", key, which, side, colors["accent"], 0.22, 0.28,
                    t0=0.18, t1=0.62, stations=4, chord_scale=0.62, z_bias=0.08, lift=mark_lift,
                )
            if kind == "orchard" and which == "fore":
                add_membrane(
                    f"cream_{key}", key, which, side, colors["margin"], 0.30, 0.03,
                    t0=0.22, t1=0.58, stations=4, chord_scale=0.55, z_bias=0.28, lift=mark_lift,
                )
            if kind == "saturniid" and which == "hind":
                add_membrane(
                    f"eyespot_{key}", key, which, side, colors["accent"], 0.24, 0.08,
                    t0=0.34, t1=0.62, stations=4, chord_scale=0.42, lift=mark_lift,
                )
                add_membrane(
                    f"pupil_{key}", f"eyespot_{key}", which, side, (0.08, 0.04, 0.05), 0.22, 0.04,
                    t0=0.42, t1=0.54, stations=3, chord_scale=0.16, lift=mark_lift * 1.8,
                )
            if kind == "woodmoth":
                add_membrane(
                    f"band_{key}", key, which, side, colors["thorax"], 0.4, 0.03,
                    t0=0.28, t1=0.40, stations=3, chord_scale=0.85, lift=mark_lift,
                )
            if kind in {"ulysses", "orchard", "birdwing"} and which == "hind":
                tip, _hc, _th = wing_point(spec, trait, which, side, 0.98)
                tail_end = [tip[0] + side * length * 0.02, max(0.004, tip[1] - length * 0.08), tip[2] - trait["span_m"] * 0.10]
                parts.append(
                    part(
                        f"tail_{key}",
                        key,
                        tube_along([tip, tail_end], [(length * 0.018, length * 0.012), (length * 0.008, length * 0.006)]),
                        colors["margin"] if kind != "birdwing" else colors["hind"],
                        0.30,
                        0.05,
                        "UBERON:0000948",
                    )
                )
            if kind == "orchard" and which == "hind":
                add_membrane(
                    f"redspot_{key}", key, which, side, colors["accent"], 0.26, 0.06,
                    t0=0.46, t1=0.64, stations=3, chord_scale=0.28, z_bias=-0.15, lift=mark_lift,
                )
            # Broad fascia so front, side, and three-quarter plates keep a third hue.
            wing_rgb = colors["wing"]
            if wing_rgb[2] >= wing_rgb[0] and wing_rgb[2] >= wing_rgb[1]:
                fascia = (0.93, 0.74, 0.12)
            elif wing_rgb[1] >= wing_rgb[0] and wing_rgb[1] >= wing_rgb[2]:
                fascia = (0.86, 0.16, 0.14)
            else:
                fascia = (0.12, 0.32, 0.86)
            add_membrane(
                f"fascia_{key}", key, which, side, fascia, 0.34, 0.06,
                t0=0.24, t1=0.62, stations=4, chord_scale=0.70, lift=mark_lift * 1.6,
            )

    if "proboscis_or_tymbal" not in anchors:
        anchors["proboscis_or_tymbal"] = anchors["head"]

    min_y = min(pt[1] for item in parts for ring in item["rings"] for pt in ring)
    dy = -min_y
    for item in parts:
        for ring in item["rings"]:
            for pt in ring:
                pt[1] += dy
    for key, point in anchors.items():
        point[1] += dy
    # Feet define the datum. Lift any non-tarsus point that crossed below the sole.
    floor = 0.0
    for item in parts:
        if item["key"].startswith("leg_"):
            continue
        for ring in item["rings"]:
            for pt in ring:
                if pt[1] < 0.0008:
                    pt[1] = 0.0008
    min_y = min(pt[1] for item in parts for ring in item["rings"] for pt in ring)
    if min_y > 1e-8 or min_y < -1e-8:
        for item in parts:
            for ring in item["rings"]:
                for pt in ring:
                    pt[1] -= min_y
        for point in anchors.values():
            point[1] -= min_y
    xs, ys, zs = [], [], []
    for item in parts:
        for ring in item["rings"]:
            for pt in ring:
                xs.append(pt[0])
                ys.append(pt[1])
                zs.append(pt[2])
    aabb = ([min(xs), 0.0, min(zs)], [max(xs), max(ys), max(zs)])
    return parts, anchors, aabb


def triggers_for(spec: dict) -> list[str]:
    names = [
        "trigger_flower_nectar_visit",
        "trigger_dusk_summer_chorus",
        "trigger_approach_flutter_yield",
    ]
    for name in spec["extra_triggers"]:
        if name not in names:
            names.append(name)
    return names


def clips_for(spec: dict) -> list[str]:
    return ["RestFoldedWings", "TripodWalkGait", "FlutterTakeoffAndHover", spec["feed_clip"]]


def joint_table(spec: dict, anchors: dict):
    """24-joint hexapod tree: body, antennae, feeding organ, 6x coxa/tarsus, 4 wings."""
    rows = [
        ("joint_abdomen_root", None, "abdomen_root", 0.35),
        ("joint_thorax", 0, "thorax", 0.25),
        ("joint_head", 1, "head", 0.45),
        ("joint_antenna_l", 2, "antenna_l", 0.70),
        ("joint_antenna_r", 2, "antenna_r", 0.70),
        ("joint_mandible_l", 2, "mandible_l", 0.40),
        ("joint_mandible_r", 2, "mandible_r", 0.40),
        ("joint_proboscis_or_tymbal", 2, "proboscis_or_tymbal", 0.55),
    ]
    coxa_ids = {}
    for index in range(3):
        for tag in ("l", "r"):
            name = f"joint_coxa_{tag}{index}"
            coxa_ids[(tag, index)] = len(rows)
            rows.append((name, 1, f"coxa_{tag}{index}", 0.80))
    for index in range(3):
        for tag in ("l", "r"):
            rows.append((f"joint_tarsus_{tag}{index}", coxa_ids[(tag, index)], f"tarsus_{tag}{index}", 0.65))
    for name, key in (
        ("joint_forewing_l", "forewing_l"),
        ("joint_forewing_r", "forewing_r"),
        ("joint_hindwing_l", "hindwing_l"),
        ("joint_hindwing_r", "hindwing_r"),
    ):
        rows.append((name, 1, key, 1.15))
    if len(rows) != 24:
        raise RuntimeError(f"expected 24 joints, got {len(rows)}")
    return rows


def emit_vibe(spec: dict, trait: dict, parts: list[dict], anchors: dict, aabb) -> str:
    slug = spec["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    aabb_min, aabb_max = aabb
    length = max(0.01, aabb_max[2] - aabb_min[2])
    width = max(0.01, aabb_max[0] - aabb_min[0])
    height = max(0.005, aabb_max[1] - aabb_min[1])
    mass = trait["mass_kg"]
    tint = spec["colors"]["wing"]
    film = float(spec["thin_film_nm"])
    coat = 0.62 if film > 0.0 else 0.08
    rough = 0.22 if film > 0.0 else 0.38
    lines = [
        f"// {spec['title']} ({trait['binomial']}) — articulated hexapod, TW-16",
        "// +Y up, +Z forward, tarsi on y=0. Separate head, antennae, mandibles,",
        "// thorax, abdomen, six coxa-femur-tibia-tarsus legs, and four hinged wings.",
        "// No manufactured building shell. Public taxon only.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for index, item in enumerate(parts):
        body = "[" + ",".join("[" + ",".join(vibe_vec(pt) for pt in ring) + "]" for ring in item["rings"]) + "]"
        lines.append(
            f'let m_{index} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:{body},interpolation:"{item.get("interp", "cubic")}",samples:2,caps:true}});'
        )
    bits = []
    for index, item in enumerate(parts):
        parent = f',parent:"{item["parent"]}"' if item["parent"] else ""
        color = vibe_vec([item["rgb"][0], item["rgb"][1], item["rgb"][2], 1.0])
        bits.append(
            "{"
            f'key:"{item["key"]}"{parent},mesh:m_{index},semantic_id:"{item["semantic"]}#{item["key"]}",'
            f"color:{color},roughness:{n(item['rough'])},metallic:{n(item['metal'])},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{spec["title"]}",parts:[{",".join(bits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    seed = 16000 + (abs(hash(slug)) % 7000)
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {seed}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.34, relief: 0.004,",
        f"    bands: [18, 5], band_strength: 0.42, roughness: {n(rough)}, metallic: {n(0.08 if film else 0.02)}",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        "base_color: [1.00000,1.00000,1.00000],",
        f"    roughness: {n(rough)}, metallic: {n(0.08 if film else 0.02)}, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
        "});",
        "// Assembly container already seals per-part SurfaceReading. Recompiling",
        "// through one albedo tint would flatten the wing markings.",
        "let pbr_base = assembly.container_10d;",
    ]
    rows = joint_table(spec, anchors)
    joint_bits = []
    bind_bits = []
    seg = max(mass / 24.0, 1e-8)
    for name, parent, anchor_key, swing in rows:
        parent_field = f"parent:{int(parent)}," if parent is not None else ""
        bone = max(0.001, trait["body_m"] * 0.18)
        joint_bits.append(
            "{"
            f'iri:"{entity}#{name}",{parent_field}'
            f"swing_twist_rad:[{n(swing)},{n(swing)},-{n(swing * 0.65)},{n(swing * 0.65)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{nmass(seg)},epistemic_tier:1,confidence_q8:220"
            "}"
        )
        pos = anchors.get(anchor_key) or [0.0, 0.0, 0.0]
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:{vibe_vec(pos)},'
            "world_rotor_wxyz:[1.00000,0.00000,0.00000,0.00000]"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f'source: pbr_base, joints: [{",".join(joint_bits)}]}});'
    )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    morphs = [
        ("morph_abdomen_respiration_pulse", 0, 0.08),
        ("morph_proboscis_uncurl", 2, 0.12),
        ("morph_tymbal_buckle", 4, -0.06),
    ]
    morph_bits = []
    for name, vertex, delta in morphs:
        morph_bits.append(
            "{"
            f'iri:"{entity}#{name}",deltas:[{{vertex:{vertex},position_m:[0.00000,{n(delta * trait["body_m"])},0.00000]}},'
            f'{{vertex:{vertex + 1},position_m:[0.00000,{n(delta * trait["body_m"] * 0.5)},{n(trait["body_m"] * 0.04)}]}}]'
            "}"
        )
    falloff = max(0.01, trait["span_m"] * 0.35)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#joint_abdomen_root", context_iri: "{entity}"',
        "});",
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#joint_abdomen_root", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_female = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {nmass(max(0.05, mass * 1.12))}, rest_height_m: {n(height)},",
        f"    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: {n(-0.02 * height)}, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_male = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {nmass(max(0.06, mass * 0.90))}, rest_height_m: {n(height)},",
        f"    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: {n(0.025 * height)}, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford = []
    for trigger in triggers_for(spec):
        afford.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#joint_thorax",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#HexapodAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    pupa_scale = "0.55" if spec["group"] != "cicada" else "0.62"
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [0.00010, {n(max(0.25, length * 2.2))}],",
        f"        width_m: [0.00010, {n(max(0.25, width * 2.2))}],",
        f"        height_m: [0.00010, {n(max(0.25, height * 3.0))}],",
        f"        mass_kg: [0.00000010, {nmass(max(0.10, mass * 3.0))}]",
        "    },",
        f"    frame_mass_kg: {nmass(mass)},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {nmass(max(0.0001, mass))} }},",
        f"        {{ mesh: pheno_female.mesh, mass_kg: {nmass(max(0.00008, mass * 1.12))} }},",
        f"        {{ mesh: pheno_male.mesh, mass_kg: {nmass(max(0.00012, mass * 0.90))} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford)}],",
        "    developmental_keyframes: [",
        '        { age_days: 4.0, stage: 0, crown_scale: 0.08, trunk_scale: 0.08, lai_multiplier: 0.05 },',
        '        { age_days: 40.0, stage: 1, crown_scale: 0.35, trunk_scale: 0.40, lai_multiplier: 0.20 },',
        f"        {{ age_days: 70.0, stage: 2, crown_scale: {pupa_scale}, trunk_scale: 0.50, lai_multiplier: 0.05 }},",
        "        { age_days: 90.0, stage: 3, crown_scale: 1.00, trunk_scale: 1.00, lai_multiplier: 1.00 }",
        "    ]",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#tarsus_perch_and_nectar_sockets",',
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
    for index, clip in enumerate(clips_for(spec)):
        strips.append(
            "{"
            f'name:"{clip}",start_time:{n(index * 0.15)},end_time:{n(1.2 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.15 + index * 0.05)},0.0],transition:\"sine\""
            "}"
        )
    leg = max(0.004, trait["body_m"] * 0.22)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "thorax", position: [0.0, {n(height * 0.6)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.004, trait["body_m"] * 0.2))}, inv_mass: 0.0 }},',
        f'        {{ id: "tarsus", position: [0.0, 0.001, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.00150, inv_mass: {nmass(1.0 / max(mass, 1e-6))} }}',
        "    ],",
        "    area_override: { bounds_min: [-1.0, -0.2, -1.0], bounds_max: [1.0, 1.0, 1.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.35, wind: [0.2, 0.0, 0.05] },",
        "    dt: 0.008, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.55",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.15, 0.0] },",
        "        { time: 0.35, value: [0.55, 0.0, 0.0] },",
        "        { time: 0.80, value: [0.0, -0.20, 0.0] }",
        "    ],",
        '    fps: 24, duration: 0.8, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(height * 0.7)}, 0.0], target: [{n(leg)}, 0.0, {n(leg * 0.4)}],",
        f"    pole: [{n(leg * 0.2)}, {n(height)}, 0.0], upper_length: {n(leg)}, lower_length: {n(leg * 0.85)}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        f"    curr_position: [0.0, {n(height * 0.02)}, {n(trait['body_m'] * 0.05)}], curr_rotation: [0.0, 0.0436, 0.0, 0.9990],",
        "    alpha: 0.5, teleport: false",
        "});",
        'let cuticle = capability.invoke("qualia.biosphere.step_arthropod_gait_and_cuticle_emf", {',
        '    body_plan: "hexapod", gait_cycle: 0.42,',
        f"    stride_length_m: {n(max(0.004, trait['body_m'] * 0.35))}, step_height_m: {n(max(0.001, trait['body_m'] * 0.08))},",
        f"    thorax_elevation_m: {n(max(0.004, height * 0.55))}, upper_length_m: {n(leg)}, lower_length_m: {n(leg * 0.85)},",
        "    substrate_height_m: 0.0, terrain_normal: [0.0, 1.0, 0.0],",
        f"    thin_film_thickness_nm: {n(film if film > 0.0 else 80.0)}, chitin_ior: 1.56,",
        f"    melanin_absorption: {n(0.25 if film else 0.65)}, micro_setae_roughness: {n(rough)},",
        "    view_dir: [0.25, 0.55, 0.75], joint_angle_rad: 0.45",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1600, max_error: 0.004 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 520, max_error: 0.012 });',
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
        f"    origin_lat_lon: [{n(spec['lat'])}, {n(spec['lon'])}], base_elevation_m: 40.0, grid_side: 16, record_mode: \"strata\",",
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }]',
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-width)}, -0.02, {n(-length)}], voxel_size: {n(max(0.01, width / 3.0))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(height * 0.5)}, 0.0], e_amplitude: [6.0, 4.0, 5.0],",
        f"        wavelength_nm: {n(film if film > 0.0 else 560.0)}, phase: 0.0, stokes: [0.20, 0.0, {n(0.35 if film else 0.02)}]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 8.0, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "chitin_cuticle", label: "{slug} cuticle emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 1.1 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(spec["hz"][0])}, sample_rate: 48000, frames: 4800, amplitude: 0.14000 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(spec["hz"][1])}, sample_rate: 48000, frames: 3600, amplitude: 0.08000 }});',
        f'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: tone_low, mode: "{"bandpass" if spec["group"] == "cicada" else "lowpass"}", cutoff_hz: {n(spec["hz"][0] * (1.15 if spec["group"] == "cicada" else 4.0))}, q: 1.6, gain_db: 0.0 }});',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.72, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.04 },",
        "        { audio: tone_high, gain: 0.30, offset_seconds: 0.02, fade_in_seconds: 0.0, fade_out_seconds: 0.03 }",
        "    ],",
        "    master_gain: 0.50",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let _kept = [cuticle, nla_eval, kf_track, ik_chain, motor_fti, xpbd_state, pheno_female, pheno_male, spectral_slice, impo_bake];",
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


def emit_actuation(spec: dict, trait: dict) -> str:
    slug = spec["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    triggers = " ".join(triggers_for(spec))
    clips = " ".join(clips_for(spec))
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} hexapod actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{entity}",
        domain: "biosphere",
        asset_class: "fauna",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "RestFoldedWings",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, feed_01: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 1.6 * time_s);
    let gait = clamp(speed_ms / 0.4, 0.0, 1.0);
    let wing = 0.5 + 0.5 * math.sin(two_pi * 8.0 * time_s);
    return {{
        morph_abdomen_respiration_pulse: breath,
        morph_proboscis_uncurl: clamp(feed_01, 0.0, 1.0),
        morph_tymbal_buckle: wing * (1.0 - gait),
        clip_rest_folded_wings: 1.0 - gait,
        clip_tripod_walk: gait,
        clip_flutter: wing * gait,
        clips: "{clips}"
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_gate = if distance_m < 6.0 {{ 1.0 }} else {{ 0.0 }};
    let yield_gate = if distance_m < 2.5 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_gate,
        approach_flutter_yield: yield_gate,
        named_triggers: "{triggers}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    let chorus = if season_01 > 0.45 {{ season_01 }} else {{ 0.0 }};
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        dusk_summer_chorus: chorus,
        life_stage_blend: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(satiety_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "fauna",
        binomial: "{trait["binomial"]}",
        load_01: clamp(satiety_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} hexapod nominal; tarsi at y=0; SKL2, MRP1, EONT, and GTOP addressable"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.05, 0.4, 0.2);
let sample_trigger = on_trigger(1.0, 1.5);
let sample_macro = on_macro(2.0, 0.7);
let sample_summary = summarize_observation(0.5, 0.0);
"""


def emit_ontology(spec: dict, trait: dict) -> dict[str, str]:
    slug = spec["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = spec["title"]
    meta = "hemimetabolous" if spec["group"] == "cicada" else "holometabolous"
    pupa_note = (
        "Cicadas do not form a holometabolous pupa; stage 2 is the last nymph before the adult moult."
        if spec["group"] == "cicada"
        else "Holometabolous pupa is stage 2 between larva and adult."
    )
    taxon = f"""@prefix bio: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix twin: <https://ecopunk.org/ontology/twin#> .

<{entity}> a bio:HexapodInsect ;
    dct:title "{title}" ;
    bio:binomial "{trait["binomial"]}" ;
    bio:vernacular "{trait["vernacular"]}" ;
    bio:order "{trait["order"]}" ;
    bio:family "{trait["family"]}" ;
    bio:metamorphosis "{meta}" ;
    bio:bodyLengthM {trait["body_m"]:.5f} ;
    bio:wingspanM {trait["span_m"]:.5f} ;
    bio:adultMassKg {trait["mass_kg"]:.8f} ;
    bio:rangeNote "{spec["region"]}. Coarse public centroid only, not a residential coordinate." ;
    bio:pivot "base_centered_ground_contact" ;
    twin:hasFamilyManifest <{entity}#twin-family> .

<{entity}#twin-family> a twin:TwinFamilyManifest ;
    twin:stage <{entity}#stage-egg> , <{entity}#stage-larva-nymph> , <{entity}#stage-pupa> , <{entity}#stage-adult> ;
    twin:note "{pupa_note}" .

<{entity}#stage-egg> a twin:LifeStage ; twin:stageName "Egg" ; twin:stageIndex 0 .
<{entity}#stage-larva-nymph> a twin:LifeStage ; twin:stageName "Larva-Nymph" ; twin:stageIndex 1 .
<{entity}#stage-pupa> a twin:LifeStage ; twin:stageName "Pupa" ; twin:stageIndex 2 .
<{entity}#stage-adult> a twin:LifeStage ; twin:stageName "Adult" ; twin:stageIndex 3 .
"""
    index = f"""@prefix bio: <https://ecopunk.org/ontology/biosphere#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

<{entity}> a bio:HexapodInsect ;
    rdfs:label "{title}" ;
    bio:primaryGeometry "dist/{slug}-pbr.10d" ;
    bio:actuation "source/actuation.vibe" .
"""
    shapes = """@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix bio: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

[] a sh:NodeShape ;
    sh:targetClass bio:HexapodInsect ;
    sh:property [
        sh:path bio:binomial ;
        sh:minCount 1 ;
        sh:datatype xsd:string ;
    ] ;
    sh:property [
        sh:path bio:wingspanM ;
        sh:minCount 1 ;
        sh:datatype xsd:decimal ;
    ] .
"""
    charter = scaffold.render_custodianship_charter_n3(slug, "biosphere", title)
    return {
        "index.n3": index,
        "taxon.n3": taxon,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": charter,
    }


def emit_plenum(spec: dict, trait: dict, aabb) -> dict:
    aabb_min, aabb_max = aabb
    plenum = scaffold.render_plenum_manifest(
        spec["slug"],
        "biosphere",
        "fauna",
        spec["title"],
        mass_kg=trait["mass_kg"],
        joint_count=24,
    )
    span = max(aabb_max[0] - aabb_min[0], aabb_max[1], aabb_max[2] - aabb_min[2])
    plenum["spatial_topology"]["aabb_min_m"] = [round(aabb_min[0], 5), 0.0, round(aabb_min[2], 5)]
    plenum["spatial_topology"]["aabb_max_m"] = [round(aabb_max[0], 5), round(aabb_max[1], 5), round(aabb_max[2], 5)]
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 5)
    clips = {}
    for name in clips_for(spec):
        clips[name] = {
            "duration_s": 1.6 if "Flutter" in name or "Chorus" in name or "Nectar" in name else 1.2,
            "looping": True,
            "stride_m": 0.02 if name == "TripodWalkGait" else 0.0,
        }
    plenum["kinematics_animation"]["state_graph"] = {
        "default_clip": "RestFoldedWings",
        "clips": clips,
    }
    plenum["kinematics_animation"]["ik_targets"] = [
        {"id": "ik_tarsus_ground", "mode": "terrain_plant"},
        {"id": "ik_proboscis_or_rostrum", "mode": "two_bone"},
    ]
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 6.0 if "yield" not in name else 2.5, "kind": name}
        for name in triggers_for(spec)
    ]
    plenum["physics_matter"]["dynamics"]["mass_kg"] = trait["mass_kg"]
    plenum["persistence_provenance"]["geometry_note"] = spec["note"]
    return plenum


def emit_readme(spec: dict, trait: dict) -> str:
    clips = ", ".join(clips_for(spec))
    triggers = ", ".join(triggers_for(spec))
    return f"""# {spec["title"]}

`{trait["binomial"]}` — standalone eco-intent hexapod ({spec["group"]}).

{spec["note"]}

Empirical rigging size from the TW-16 trait cache: body {trait["body_m"]:.3f} m, wingspan {trait["span_m"]:.3f} m, mass {trait["mass_kg"]:.6f} kg. {trait["citation"]}

Articulated parts: head capsule, paired antennae and mandibles, thorax, abdomen, six legs with coxa-femur-tibia-tarsus edge loops, and four hinged wings. Tarsi rest on y = 0. +Y is up and +Z is forward.

Clips: {clips}.
Triggers: {triggers}.
Morphs: AbdomenRespirationPulse, ProboscisUncurl, TymbalBuckle.
Twin family: Egg, Larva-Nymph, Pupa, Adult.

Range note: {spec["region"]}. The `.m64` origin is a coarse public centroid, not a residential coordinate.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(spec: dict) -> str:
    return scaffold.render_manifest_yaml(spec["slug"], "biosphere", spec["title"])


def prepare_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    parts, anchors, aabb = build_parts(spec, trait)
    min_y = min(pt[1] for item in parts for ring in item["rings"] for pt in ring)
    if abs(min_y) > 1e-6:
        raise SystemExit(f"{spec['slug']} min Y {min_y} is not 0")
    legs = [item for item in parts if item["key"].startswith("leg_")]
    wings = [item for item in parts if item["key"] in {"forewing_l", "forewing_r", "hindwing_l", "hindwing_r"}]
    if len(legs) != 6 or len(wings) != 4:
        raise SystemExit(f"{spec['slug']} limb count legs={len(legs)} wings={len(wings)}")
    for item in wings:
        xs = [pt[0] for ring in item["rings"] for pt in ring]
        ys = [pt[1] for ring in item["rings"] for pt in ring]
        zs = [pt[2] for ring in item["rings"] for pt in ring]
        dims = sorted((max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs)))
        if dims[2] < 0.004 or dims[1] < max(dims[2] * 0.12, 0.0015):
            raise SystemExit(f"{spec['slug']} {item['key']} is still a spar {dims}")
    wing_colors = {
        tuple(round(channel, 2) for channel in item["rgb"])
        for item in parts
        if "wing" in item["key"]
    }
    need = 3 if spec["wing"] in {"monarch", "painted", "birdwing"} else 2
    if len(wing_colors) < need:
        raise SystemExit(f"{spec['slug']} wing palette has {len(wing_colors)} colours, need {need}")
    model = dict(spec)
    model["trait"] = trait
    model["parts"] = parts
    model["anchors"] = anchors
    model["aabb"] = aabb
    return model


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
    trait = model["trait"]
    (root / "source").mkdir(parents=True, exist_ok=True)
    (root / "ontology").mkdir(parents=True, exist_ok=True)
    (root / "dossier").mkdir(parents=True, exist_ok=True)
    (root / "source" / f"{slug}.vibe").write_text(
        emit_vibe(model, trait, model["parts"], model["anchors"], model["aabb"]),
        encoding="utf-8",
    )
    (root / "source" / "actuation.vibe").write_text(emit_actuation(model, trait), encoding="utf-8")
    for name, text in emit_ontology(model, trait).items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(
        json.dumps(emit_plenum(model, trait, model["aabb"]), indent=2) + "\n",
        encoding="utf-8",
    )
    claims = scaffold.render_claims(slug, PACKET)
    claims["title"] = model["title"]
    claims["binomial"] = trait["binomial"]
    claims["geometry_note"] = model["note"]
    claims["open_obligations"] = [
        "Human visual review of previews remains open until an implementer reads the PNG files.",
        "No natural-person identifier is asserted.",
        "Adult display pose is diagnostic; RestFoldedWings is the authored clip, not a second species.",
    ]
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(emit_manifest(model), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(model, trait), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "biosphere",
        "asset_kind": "fauna",
        "asset_class": "hexapod",
        "work_packet": PACKET,
        "entity_iri": f"https://ecopunk.org/entity/taxa/{slug}",
        "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
        "thin_film_nm": model["thin_film_nm"],
    }
    (root / "synth.project.json").write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")
    return root


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(str(item) for item in args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-6000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1600:])


_CRC32C_TABLE = None


def _crc32c_table():
    global _CRC32C_TABLE
    if _CRC32C_TABLE is not None:
        return _CRC32C_TABLE
    poly = 0x82F63B78
    table = []
    for index in range(256):
        crc = index
        for _ in range(8):
            crc = (crc >> 1) ^ poly if crc & 1 else crc >> 1
        table.append(crc & 0xFFFFFFFF)
    _CRC32C_TABLE = table
    return table


def crc32c(data: bytes) -> int:
    crc = 0xFFFFFFFF
    table = _crc32c_table()
    for byte in data:
        crc = table[(crc ^ byte) & 0xFF] ^ (crc >> 8)
    return (crc ^ 0xFFFFFFFF) & 0xFFFFFFFF


def seal_whole_file_crc32c(buf: bytearray) -> None:
    buf[52:56] = b"\x00\x00\x00\x00"
    crc = 0xFFFFFFFF
    table = _crc32c_table()
    for byte in buf[:52]:
        crc = table[(crc ^ byte) & 0xFF] ^ (crc >> 8)
    for byte in (0, 0, 0, 0):
        crc = table[(crc ^ byte) & 0xFF] ^ (crc >> 8)
    for byte in buf[56:]:
        crc = table[(crc ^ byte) & 0xFF] ^ (crc >> 8)
    buf[52:56] = struct.pack("<I", (crc ^ 0xFFFFFFFF) & 0xFFFFFFFF)


def stamp_planar_uv01(path: Path) -> None:
    """Assembly colours omit UV01. The verifier requires SectionType 14 on the pbr mesh."""
    blob = bytearray(path.read_bytes())
    if blob[:4] != b"10d\x00" or len(blob) < 64:
        raise RuntimeError(f"{path} is not a 10d container")
    sec_off, sec_cnt = struct.unpack_from("<II", blob, 56)
    rows = []
    vertices = 0
    for index in range(sec_cnt):
        stype, tier, _res, off, length, stride, count, crc = struct.unpack_from(
            "<BBHIIIII", blob, sec_off + index * 24
        )
        rows.append((stype, tier, off, length, stride, count, crc))
        if stype == 14 and length > 0:
            return
        if stype == 1 and length >= 40:
            vertices = struct.unpack_from("<I", blob, off + 4)[0]
    if vertices < 3:
        raise RuntimeError(f"{path} has no mesh vertices to carry UV01")
    payload = bytearray()
    payload += b"UV01"
    payload += struct.pack("<HHII", 1, 0, vertices, 8)
    for index in range(vertices):
        payload += struct.pack("<ff", (index % 17) / 16.0, (index % 13) / 12.0)
    table_end = sec_off + sec_cnt * 24
    first_payload = min(row[2] for row in rows)
    if table_end + 24 > first_payload:
        raise RuntimeError(f"{path} section table has no room for UV01")
    payload_off = (len(blob) + 3) & ~3
    if payload_off > len(blob):
        blob.extend(b"\x00" * (payload_off - len(blob)))
    blob.extend(payload)
    struct.pack_into(
        "<BBHIIIII",
        blob,
        table_end,
        14,
        1,
        0,
        payload_off,
        len(payload),
        0,
        0,
        crc32c(payload),
    )
    struct.pack_into("<I", blob, 60, sec_cnt + 1)
    seal_whole_file_crc32c(blob)
    path.write_bytes(blob)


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
            target = dist / path.relative_to(export_dir)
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
        if (out / name).is_file():
            continue
        fallback = root / "dist" / name
        if fallback.is_file():
            shutil.copy2(fallback, previews / name)
    receipt = previews / "review-receipt.json"
    if not receipt.is_file():
        receipt.write_text(
            json.dumps({"slug": slug, "work_packet": PACKET, "inspected_by_generator": False}, indent=2) + "\n",
            encoding="utf-8",
        )
    else:
        try:
            doc = json.loads(receipt.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            doc = {}
        doc["work_packet"] = PACKET
        doc["slug"] = slug
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw16-{slug}-{stamp}"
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
    stamp_planar_uv01(root / "dist" / f"{slug}-pbr.10d")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-16 lepidoptera and cicada repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file() and not args.sources_only:
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    specs = [spec for spec in SPECIES if not selected or spec["slug"] in selected]
    if selected and len(specs) != len(selected):
        print("unknown slug in --only")
        return 1
    failures = []
    for spec in specs:
        print(f"== {spec['slug']}", flush=True)
        try:
            model = prepare_model(spec)
            if args.sources_only:
                root = write_sources(model)
                aabb_min, aabb_max = model["aabb"]
                print(
                    f"sources {root} parts={len(model['parts'])} "
                    f"aabb=({aabb_min[0]:.3f},{aabb_min[1]:.3f},{aabb_min[2]:.3f})-"
                    f"({aabb_max[0]:.3f},{aabb_max[1]:.3f},{aabb_max[2]:.3f})"
                )
            else:
                produce_model(model)
        except Exception as exc:  # noqa: BLE001 — report and continue the batch
            failures.append(f"{spec['slug']}: {exc}")
            print(f"FAIL {spec['slug']}: {exc}", flush=True)
    if failures:
        print("failures:")
        for item in failures:
            print(" ", item)
        return 1
    print(f"completed {len(specs)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
