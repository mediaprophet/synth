#!/usr/bin/env python3
"""Wave 2 & 3 Woody Canopy, Grafted Orchard Chimera, Shrub & Tree-Fern Upgrader (16 Taxa).

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
Fixes terminal shoot -> twiglet -> petiole -> oriented leaf-blade sub-branching,
enforces 1:1 adult SI dimensions from AusTraits, models rootstock + PO:0009008 graft-union
collar + scion on grafted cultivars (citrus-sinensis, malus-domestica), and seals full
Holographic 10D v2 + SKL2 (subterranean root + canopy + arboreal perch) + SKL1/MRP1 +
SSM1 + EONT + GTOP + 3-tier LODs + SLGA .m64 + PROSPECT .emf + N3->Q42 + QBDL v1 .hmc.
"""
from __future__ import annotations

import hashlib
import json
import math
import pathlib
import random
import re
import shutil
import subprocess
import sys

PIPE = pathlib.Path(__file__).resolve().parents[1]
ECO = PIPE.parent
sys.path.insert(0, r"C:\github\poiesis\website\tools")
from audit_all_assets import parse_10d_binary, parse_hmc_binary

SYNTH_EXE = r"C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\synth.exe"

# 16 Woody/Canopy/Grafted/Shrub/Fern Taxa with AusTraits & Agronomic Parameters
WOODY_SPECS = {
    "corymbia-aparrerinja": {
        "query_name": "Corymbia aparrerinja", "common": "Ghost Gum (Aparrerinja)", "mode": "reauthor", "arch": "ghost_gum",
        "site": [-23.70, 133.88, 580.0], "height_m": 18.5, "width_m": 13.0, "root_m": 4.8, "mass_kg": 2400.0, "sway_hz": 0.42,
        "lma": 195.0, "ldmc": 465.0, "leaf_n": 13.2, "seed_mg": 3.4, "chl": 44.0, "dom": "wild_indigenous",
        "fire": "epicormic_and_lignotuber_resprouter", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["phascolarctos-cinereus"], "tint": [0.26, 0.48, 0.28],
    },
    "citrus-sinensis": {
        "query_name": "Citrus sinensis", "common": "Grafted Sweet Orange", "mode": "reauthor", "arch": "grafted_citrus",
        "site": [-34.28, 146.05, 130.0], "height_m": 4.2, "width_m": 3.6, "root_m": 1.35, "mass_kg": 145.0, "sway_hz": 0.88,
        "lma": 138.0, "ldmc": 355.0, "leaf_n": 26.5, "seed_mg": 145.0, "chl": 56.0, "dom": "grafted_chimera_cultivar",
        "rootstock_taxon": "Poncirus trifoliata (Trifoliate Orange dwarfing Phytophthora-resistant rootstock)",
        "graft_collar_height_m": 0.22,
        "fire": "irrigated_orchard_cultivar", "perch_birds": ["corvus-coronoides"],
        "browsers": [], "tint": [0.18, 0.46, 0.16],
    },
    "malus-domestica": {
        "query_name": "Malus domestica", "common": "Grafted Orchard Apple", "mode": "reauthor", "arch": "grafted_apple",
        "site": [-35.32, 149.10, 585.0], "height_m": 4.6, "width_m": 4.2, "root_m": 1.45, "mass_kg": 165.0, "sway_hz": 0.82,
        "lma": 86.0, "ldmc": 310.0, "leaf_n": 24.8, "seed_mg": 42.0, "chl": 49.0, "dom": "grafted_chimera_cultivar",
        "rootstock_taxon": "Malus domestica 'MM106' (Woolly-aphid resistant semi-dwarfing clonal rootstock)",
        "graft_collar_height_m": 0.24,
        "fire": "deciduous_orchard_cultivar", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["ovis-aries"], "tint": [0.24, 0.48, 0.18],
    },
    "millettia-pinnata": {
        "query_name": "Millettia pinnata", "common": "Pongamia (Karanj Oilseed Tree)", "mode": "reauthor", "arch": "pinnate_tree",
        "site": [-27.47, 153.02, 35.0], "height_m": 11.5, "width_m": 9.8, "root_m": 3.2, "mass_kg": 980.0, "sway_hz": 0.55,
        "lma": 112.0, "ldmc": 360.0, "leaf_n": 31.5, "seed_mg": 1450.0, "chl": 52.0, "dom": "cultivated_wild_taxon",
        "fire": "riparian_resprouter_n_fixer", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": [], "tint": [0.20, 0.48, 0.18],
    },
    "jatropha-curcas": {
        "query_name": "Jatropha curcas", "common": "Physic Nut (Biofuel Shrub-Tree)", "mode": "reauthor", "arch": "jatropha",
        "site": [-23.38, 150.51, 40.0], "height_m": 3.8, "width_m": 3.4, "root_m": 1.6, "mass_kg": 85.0, "sway_hz": 0.95,
        "lma": 76.0, "ldmc": 225.0, "leaf_n": 27.4, "seed_mg": 680.0, "chl": 46.0, "dom": "selective_breeding_crop",
        "fire": "succulent_caudex_drought_deciduous", "perch_birds": [],
        "browsers": [], "tint": [0.28, 0.52, 0.20],
    },
    "callistemon-sieberi": {
        "query_name": "Callistemon sieberi", "common": "River Bottlebrush", "mode": "reauthor", "arch": "bottlebrush",
        "site": [-35.33, 148.95, 540.0], "height_m": 3.6, "width_m": 3.2, "root_m": 1.8, "mass_kg": 78.0, "sway_hz": 0.92,
        "lma": 162.0, "ldmc": 430.0, "leaf_n": 14.5, "seed_mg": 0.12, "chl": 45.0, "dom": "wild_indigenous",
        "fire": "riparian_lignotuber_resprouter", "perch_birds": ["corvus-coronoides"],
        "browsers": ["wallabia-bicolor"], "tint": [0.22, 0.45, 0.22],
    },
    "xanthorrhoea-australis": {
        "query_name": "Xanthorrhoea australis", "common": "Austral Grass Tree", "mode": "reauthor", "arch": "grasstree",
        "site": [-35.42, 148.98, 680.0], "height_m": 3.2, "width_m": 2.1, "root_m": 1.6, "mass_kg": 115.0, "sway_hz": 1.05,
        "lma": 245.0, "ldmc": 490.0, "leaf_n": 9.8, "seed_mg": 18.5, "chl": 41.0, "dom": "indigenous_biocultural_cultivar",
        "fire": "pyrophilic_apical_meristem_flowering", "perch_birds": [],
        "browsers": ["wallabia-bicolor"], "tint": [0.24, 0.48, 0.20],
    },
    "atriplex-nummularia": {
        "query_name": "Atriplex nummularia", "common": "Old Man Saltbush", "mode": "reauthor", "arch": "saltbush",
        "site": [-34.18, 142.16, 55.0], "height_m": 2.4, "width_m": 2.6, "root_m": 2.2, "mass_kg": 42.0, "sway_hz": 1.15,
        "lma": 142.0, "ldmc": 380.0, "leaf_n": 28.0, "seed_mg": 1.9, "chl": 33.0, "dom": "indigenous_biocultural_cultivar",
        "fire": "c4_halophyte_fodder_shrub", "perch_birds": [],
        "browsers": ["macropus-giganteus", "ovis-aries"], "tint": [0.54, 0.62, 0.56],
    },
    # 8 Existing ECO-WP-* Woody Masterpieces (augment terminal foliar sub-branching + upgrade tail/rig/hmc)
    "eucalyptus-camaldulensis": {
        "query_name": "Eucalyptus camaldulensis", "common": "River Red Gum", "mode": "augment", "inject_sprays": True,
        "site": [-35.33, 148.95, 535.0], "height_m": 24.0, "width_m": 20.0, "root_m": 5.4, "mass_kg": 6800.0, "sway_hz": 0.34,
        "lma": 188.0, "ldmc": 455.0, "leaf_n": 14.6, "seed_mg": 0.45, "chl": 46.0, "dom": "wild_indigenous",
        "fire": "epicormic_resprouter_hollow_bearer", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["phascolarctos-cinereus"], "tint": [0.24, 0.46, 0.26],
    },
    "eucalyptus-dalrympleana": {
        "query_name": "Eucalyptus dalrympleana", "common": "Mountain Gum", "mode": "augment", "inject_sprays": False,
        "site": [-35.48, 148.82, 1050.0], "height_m": 28.0, "width_m": 18.0, "root_m": 5.2, "mass_kg": 7400.0, "sway_hz": 0.32,
        "lma": 192.0, "ldmc": 460.0, "leaf_n": 14.1, "seed_mg": 0.85, "chl": 45.0, "dom": "wild_indigenous",
        "fire": "epicormic_and_lignotuber_resprouter", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["phascolarctos-cinereus"], "tint": [0.25, 0.47, 0.27],
    },
    "eucalyptus-melliodora": {
        "query_name": "Eucalyptus melliodora", "common": "Yellow Box", "mode": "augment", "inject_sprays": False,
        "site": [-35.29, 149.09, 595.0], "height_m": 22.0, "width_m": 17.5, "root_m": 4.9, "mass_kg": 5900.0, "sway_hz": 0.36,
        "lma": 184.0, "ldmc": 450.0, "leaf_n": 15.2, "seed_mg": 0.55, "chl": 47.0, "dom": "wild_indigenous",
        "fire": "epicormic_resprouter_melliferous", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["phascolarctos-cinereus"], "tint": [0.26, 0.48, 0.28],
    },
    "eucalyptus-regnans": {
        "query_name": "Eucalyptus regnans", "common": "Mountain Ash", "mode": "augment", "inject_sprays": False,
        "site": [-37.65, 145.72, 680.0], "height_m": 55.0, "width_m": 22.0, "root_m": 6.5, "mass_kg": 18500.0, "sway_hz": 0.22,
        "lma": 165.0, "ldmc": 425.0, "leaf_n": 16.4, "seed_mg": 1.25, "chl": 48.0, "dom": "wild_indigenous",
        "fire": "obligate_seeder_tallest_angiosperm", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["phascolarctos-cinereus"], "tint": [0.22, 0.46, 0.24],
    },
    "acacia-pycnantha": {
        "query_name": "Acacia pycnantha", "common": "Golden Wattle", "mode": "augment", "inject_sprays": False,
        "site": [-35.30, 149.10, 590.0], "height_m": 6.2, "width_m": 4.8, "root_m": 2.1, "mass_kg": 190.0, "sway_hz": 0.68,
        "lma": 175.0, "ldmc": 435.0, "leaf_n": 29.5, "seed_mg": 19.2, "chl": 48.0, "dom": "wild_indigenous",
        "fire": "soil_seedbank_fire_germinator_n_fixer", "perch_birds": ["corvus-coronoides"],
        "browsers": ["wallabia-bicolor"], "tint": [0.24, 0.48, 0.22],
    },
    "banksia-integrifolia": {
        "query_name": "Banksia integrifolia", "common": "Coast Banksia", "mode": "augment", "inject_sprays": False,
        "site": [-35.72, 150.18, 25.0], "height_m": 11.0, "width_m": 7.5, "root_m": 3.0, "mass_kg": 860.0, "sway_hz": 0.52,
        "lma": 215.0, "ldmc": 475.0, "leaf_n": 11.8, "seed_mg": 24.0, "chl": 44.0, "dom": "wild_indigenous",
        "fire": "epicormic_resprouter_proteoid_cluster_roots", "perch_birds": ["corvus-coronoides", "dacelo-novaeguineae"],
        "browsers": ["wallabia-bicolor"], "tint": [0.22, 0.44, 0.22],
    },
    "bursaria-spinosa": {
        "query_name": "Bursaria spinosa", "common": "Sweet Bursaria (Blackthorn)", "mode": "augment", "inject_sprays": False,
        "site": [-35.29, 149.07, 580.0], "height_m": 3.8, "width_m": 3.2, "root_m": 1.7, "mass_kg": 68.0, "sway_hz": 0.94,
        "lma": 124.0, "ldmc": 395.0, "leaf_n": 17.5, "seed_mg": 2.1, "chl": 43.0, "dom": "wild_indigenous",
        "fire": "lignotuber_resprouter_pollinator_refuge", "perch_birds": [],
        "browsers": ["wallabia-bicolor"], "tint": [0.24, 0.46, 0.20],
    },
    "dicksonia-antarctica": {
        "query_name": "Dicksonia antarctica", "common": "Soft Tree-fern", "mode": "augment", "inject_sprays": False,
        "site": [-35.44, 148.88, 820.0], "height_m": 4.8, "width_m": 4.4, "root_m": 1.5, "mass_kg": 240.0, "sway_hz": 0.76,
        "lma": 98.0, "ldmc": 315.0, "leaf_n": 18.2, "seed_mg": 0.002, "chl": 50.0, "dom": "wild_indigenous",
        "fire": "fibrous_caudex_apical_resprouter", "perch_birds": [],
        "browsers": ["wallabia-bicolor"], "tint": [0.20, 0.50, 0.18],
    },
}


# ── Vector & Oriented Terminal-Shoot / Petiole / Leaf-Blade Geometry Helpers ──

def add(a, b): return (a[0] + b[0], a[1] + b[1], a[2] + b[2])
def sub(a, b): return (a[0] - b[0], a[1] - b[1], a[2] - b[2])
def mul(a, s): return (a[0] * s, a[1] * s, a[2] * s)
def dot(a, b): return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def norm(a):
    l = math.sqrt(max(1e-12, dot(a, a)))
    return (a[0] / l, a[1] / l, a[2] / l)

def frame_tangent(t):
    t = norm(t)
    up = (0.0, 1.0, 0.0) if abs(t[1]) < 0.92 else (1.0, 0.0, 0.0)
    b = norm(cross(t, up))
    n = norm(cross(b, t))
    return t, n, b

def ring(center, n, b, rx, ry=None, k=8):
    ry = rx if ry is None else ry
    out = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        p = add(center, add(mul(n, rx * math.cos(ang)), mul(b, ry * math.sin(ang))))
        out.append([round(p[0], 4), round(p[1], 4), round(p[2], 4)])
    return out

def tube(pts, r0, r1, k=8, bulge=0.0):
    m = len(pts)
    secs = []
    for i, p in enumerate(pts):
        u = i / max(1, m - 1)
        t = sub(pts[1], pts[0]) if i == 0 else (sub(pts[-1], pts[-2]) if i == m - 1 else sub(pts[i + 1], pts[i - 1]))
        _, n, b = frame_tangent(t)
        r = max(0.001, r0 * (1.0 - u) + r1 * u + bulge * math.sin(math.pi * u))
        secs.append(ring(p, n, b, r, r, k))
    return secs

def oriented_blade(pts, w_fn, thick=0.002, fold=0.18, twist_rad=0.0):
    """True 3D oriented leaf blade along pts with optional petiole twist angle."""
    m = len(pts)
    secs = []
    ct, st = math.cos(twist_rad), math.sin(twist_rad)
    for i, p in enumerate(pts):
        u = i / max(1, m - 1)
        t = sub(pts[1], pts[0]) if i == 0 else (sub(pts[-1], pts[-2]) if i == m - 1 else sub(pts[i + 1], pts[i - 1]))
        _, n0, b0 = frame_tangent(t)
        b = add(mul(b0, ct), mul(n0, st))
        n = add(mul(n0, ct), mul(b0, -st))
        w = max(0.001, w_fn(u))
        th = max(0.0004, thick * (1.0 - 0.5 * u))
        vf = fold * w
        local = [(-w, vf), (-0.5 * w, 0.3 * vf + th), (0.5 * w, 0.3 * vf + th), (w, vf), (0.5 * w, 0.3 * vf - th), (-0.5 * w, 0.3 * vf - th)]
        secs.append([[round(q, 4) for q in add(p, add(mul(b, lx), mul(n, ly)))] for lx, ly in local])
    return secs

def grow_arc(origin, az, length, steps, pitch0=0.35, droop=0.35, wobble=0.06, down=False, rng=None):
    pts = [origin]
    p = origin
    step = length / max(1, steps)
    sgn = -1.0 if down else 1.0
    for i in range(1, steps + 1):
        u = i / steps
        phi = max(0.02, min(2.85, pitch0 + droop * (u ** 1.25)))
        waz = az + (rng.uniform(-wobble, wobble) if rng else 0.0)
        d = norm((math.sin(phi) * math.cos(waz), sgn * math.cos(phi), math.sin(phi) * math.sin(waz)))
        p = add(p, mul(d, step))
        pts.append(p)
    return pts

def fmt(obj) -> str:
    if isinstance(obj, bool): return "true" if obj else "false"
    if isinstance(obj, int): return str(obj)
    if isinstance(obj, float): return f"{obj:.4f}"
    if isinstance(obj, str): return json.dumps(obj)
    if isinstance(obj, (list, tuple)): return "[" + ",".join(fmt(x) for x in obj) + "]"
    raise TypeError(type(obj))


class WoodyBuilder:
    def __init__(self, slug: str, title: str):
        self.slug = slug
        self.title = title
        self.lines = [f"// {title} ({slug}) — 1:1 SI Woody Architecture & Oriented Terminal Foliar Sub-Branching", 'requires [capability("capability.invoke")];', ""]
        self.parts = []
        self.seq = 0

    def loft(self, prefix: str, secs, interp="cubic"):
        self.seq += 1
        var = f"m_{prefix}_{self.seq}"
        self.lines.append(f'let {var} = capability.invoke("hypermedia.manifold.loft", {{sections:{fmt(secs)},interpolation:"{interp}",samples:1,caps:true}});')
        return var

    def revolve(self, prefix: str, prof, segs=14):
        self.seq += 1
        var = f"m_{prefix}_{self.seq}"
        pts = [[round(max(r, 0.0005), 4), round(y, 4)] for r, y in prof]
        self.lines.append(f'let {var} = capability.invoke("hypermedia.manifold.revolve", {{points:{fmt(pts)},segments:{segs},interpolation:"linear",caps:true}});')
        return var

    def instance(self, prefix: str, proto: str, pts, scale=1.0):
        self.seq += 1
        var = f"m_{prefix}_{self.seq}"
        p_arr = [[round(p[0], 4), round(p[1], 4), round(p[2], 4)] for p in pts]
        self.lines.append(f'let {var}_i = capability.invoke("hypermedia.manifold.instance_on_points", {{prototype:{proto},points:{fmt(p_arr)},scale:{round(scale,3)}}});')
        self.lines.append(f'let {var} = capability.invoke("hypermedia.manifold.realize_instances", {{instances:{var}_i}});')
        return var

    def add_part(self, key: str, var: str, po: str, rgb, rough=0.62, parent=None):
        self.parts.append((key, var, po, rgb, rough, parent))


def emit_root_architecture(wb: WoodyBuilder, rng: random.Random, root_depth: float, spread_r: float, collar_r: float, c_root=(0.38, 0.26, 0.16)):
    """Subterranean taproot + 7 primary lateral roots + vertical sinker roots below y=0."""
    tap = grow_arc((0.0, 0.08, 0.0), 0.2, root_depth, 6, pitch0=0.05, droop=0.12, down=True, rng=rng)
    v_tap = wb.loft("taproot", tube(tap, collar_r * 0.95, collar_r * 0.12, 8))
    wb.add_part("taproot_core", v_tap, "PO:0020127", c_root, 0.86)
    for i in range(7):
        az = 2.0 * math.pi * i / 7.0 + rng.uniform(-0.14, 0.14)
        lat = grow_arc((math.cos(az) * collar_r * 0.65, -0.04, math.sin(az) * collar_r * 0.65), az, spread_r * rng.uniform(0.75, 1.05), 6, pitch0=1.22, droop=-0.22, down=True, wobble=0.14, rng=rng)
        v_lat = wb.loft(f"lat_root_{i}", tube(lat, collar_r * 0.42, collar_r * 0.05, 6))
        wb.add_part(f"lateral_root_{i}", v_lat, "PO:0000042", c_root, 0.86, "taproot_core")
        # Sinker root dropping from mid-lateral
        snk = grow_arc(lat[3], az + 0.3, root_depth * 0.55, 4, pitch0=0.14, droop=0.10, down=True, rng=rng)
        v_snk = wb.loft(f"sinker_{i}", tube(snk, collar_r * 0.18, collar_r * 0.04, 5))
        wb.add_part(f"sinker_root_{i}", v_snk, "PO:0000042", c_root, 0.88, f"lateral_root_{i}")


def emit_terminal_foliar_spray(
    wb: WoodyBuilder, rng: random.Random, origin, shoot_az: float, parent_key: str, tag: str,
    twig_len: float, leaf_len: float, leaf_w: float, n_leaves: int,
    c_twig, c_leaf, leaf_style="broad", pendulous=False
):
    """Explicit terminal shoot -> forked twiglets -> twisted petioles -> oriented 3D leaf blades!"""
    pitch0 = 1.55 if pendulous else 0.78
    droop = 0.75 if pendulous else 0.32
    twig = grow_arc(origin, shoot_az, twig_len, 4, pitch0=pitch0, droop=droop, wobble=0.12, rng=rng)
    v_tw = wb.loft(f"twig_{tag}", tube(twig, max(0.004, twig_len * 0.028), max(0.002, twig_len * 0.012), 5))
    tw_key = f"terminal_shoot_{tag}"
    wb.add_part(tw_key, v_tw, "PO:0025073", c_twig, 0.68, parent_key)

    # 2 sub-branching twiglets per terminal shoot + phyllotactic leaves along each
    sub_axes = [twig]
    for fk in (-1, 1):
        faz = shoot_az + fk * 0.65 + rng.uniform(-0.12, 0.12)
        sub_tw = grow_arc(twig[2], faz, twig_len * 0.72, 3, pitch0=pitch0 + 0.12, droop=droop, rng=rng)
        v_stw = wb.loft(f"twiglet_{tag}_{1 if fk>0 else 0}", tube(sub_tw, max(0.003, twig_len * 0.018), max(0.0015, twig_len * 0.009), 5))
        wb.add_part(f"twiglet_{tag}_{1 if fk>0 else 0}", v_stw, "PO:0025073", c_twig, 0.68, tw_key)
        sub_axes.append(sub_tw)

    leaf_idx = 0
    for ax_pts in sub_axes:
        per_ax = max(3, n_leaves // 3)
        for li in range(per_ax):
            u = (li + 1) / (per_ax + 0.4)
            seg_f = u * (len(ax_pts) - 1)
            si = min(len(ax_pts) - 2, int(seg_f))
            frac = seg_f - si
            node = add(mul(ax_pts[si], 1.0 - frac), mul(ax_pts[si + 1], frac))
            laz = shoot_az + (leaf_idx * 2.39996)
            lpitch = (2.15 + rng.uniform(-0.25, 0.25)) if pendulous else (1.05 + rng.uniform(-0.28, 0.32))
            ldroop = 0.55 if pendulous else 0.28
            # Petiole + blade centerline
            l_pts = grow_arc(node, laz, leaf_len * rng.uniform(0.85, 1.15), 4, pitch0=lpitch, droop=ldroop, wobble=0.08, rng=rng)
            if leaf_style == "falcate":
                # Sickle curve + vertical isobilateral twist
                w_fn = lambda t, lw=leaf_w: lw * math.sin(math.pi * (t ** 0.72)) * (1.0 - 0.22 * t)
                twist = 1.25 + rng.uniform(-0.25, 0.25)
            elif leaf_style == "pinnate":
                w_fn = lambda t, lw=leaf_w: lw * (0.35 + 0.65 * abs(math.sin(3.0 * math.pi * t))) * (1.0 - 0.2 * t ** 2)
                twist = rng.uniform(-0.25, 0.25)
            elif leaf_style == "palmate":
                w_fn = lambda t, lw=leaf_w: lw * math.sin(math.pi * min(1.0, t ** 0.55)) * (0.65 + 0.35 * math.cos(4.0 * math.pi * t))
                twist = rng.uniform(-0.2, 0.2)
            else:
                w_fn = lambda t, lw=leaf_w: lw * math.sin(math.pi * min(1.0, t ** 0.65)) * (1.0 - 0.12 * t)
                twist = rng.uniform(-0.30, 0.30)
            c_jit = [max(0.0, min(1.0, c + rng.uniform(-0.035, 0.035))) for c in c_leaf]
            v_lf = wb.loft(f"leaf_{tag}_{leaf_idx}", oriented_blade(l_pts, w_fn, thick=max(0.0015, leaf_w * 0.06), fold=0.16, twist_rad=twist), interp="linear")
            wb.add_part(f"leaf_{tag}_{leaf_idx}", v_lf, "PO:0025034", c_jit, 0.48, tw_key)
            leaf_idx += 1
    return twig[-1]


def build_reauthored_woody(slug: str, spec: dict, rng: random.Random) -> str:
    wb = WoodyBuilder(slug, f"{spec['query_name']} ({spec['common']})")
    H = spec["height_m"]
    W = spec["width_m"]
    R = spec["root_m"]
    arch = spec["arch"]

    if arch == "ghost_gum":
        emit_root_architecture(wb, rng, R, W * 0.48, 0.46, c_root=(0.42, 0.28, 0.17))
        stocking = [(0.0, -0.05, 0.0), (0.04, 0.85, 0.02), (0.08, 1.95, 0.04)]
        wb.add_part("basal_ochre_stocking", wb.loft("stocking", tube(stocking, 0.52, 0.40, 12)), "PO:0009047", [0.74, 0.62, 0.48], 0.72, "taproot_core")
        trunk = [(0.08, 1.85, 0.04), (0.18, 4.8, 0.10), (0.06, 7.8, -0.08), (-0.12, 10.6, 0.06), (0.04, 13.8, -0.04)]
        wb.add_part("ghost_white_trunk", wb.loft("trunk", tube(trunk, 0.40, 0.18, 12)), "PO:0009047", [0.93, 0.92, 0.89], 0.36, "basal_ochre_stocking")
        # Build 4 compass-sector branched weeping-foliage cluster prototypes (each merged into 1 mesh!)
        sector_protos = []
        for sec_i in range(4):
            sec_az = sec_i * (math.pi / 2.0) + 0.35
            sub_wb = WoodyBuilder(slug, f"spray_{sec_i}")
            sub_wb.lines = []
            emit_terminal_foliar_spray(
                sub_wb, rng, (0.0, 0.0, 0.0), sec_az, None, f"proto_{sec_i}",
                twig_len=1.45, leaf_len=0.72, leaf_w=0.11, n_leaves=15,
                c_twig=[0.66, 0.34, 0.26], c_leaf=[0.24, 0.48, 0.28], leaf_style="falcate", pendulous=True
            )
            wb.lines.extend(sub_wb.lines)
            sp_parts = []
            for k_p, v_p, po_p, rgb_p, r_p, _ in sub_wb.parts:
                sp_parts.append(f'{{key:"{k_p}",mesh:{v_p},semantic_id:"{po_p}#{k_p}",color:{fmt([round(c,3) for c in rgb_p]+[1.0])},roughness:{r_p},metallic:0.0,shading:"smooth"}}')
            wb.lines.append(f'let spray_asm_{sec_i} = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"spray_{sec_i}",parts:[{",".join(sp_parts)}]}});\n')
            sector_protos.append(f"spray_asm_{sec_i}.mesh")

        sector_pts = [[] for _ in range(4)]
        tips = []
        for bi in range(6):
            az = 2.0 * math.pi * bi / 6.0 + 0.22
            y0 = 6.8 + 1.15 * bi
            bough = grow_arc((0.0, y0, 0.0), az, 5.2, 5, pitch0=0.72, droop=0.14, wobble=0.10, rng=rng)
            b_key = f"primary_bough_{bi}"
            wb.add_part(b_key, wb.loft(b_key, tube(bough, 0.21, 0.09, 9)), "PO:0025073", [0.92, 0.91, 0.88], 0.38, "ghost_white_trunk")
            for si in range(3):
                saz = az + (si - 1) * 0.68
                sec = grow_arc(bough[2 + (si % 3)], saz, 2.8, 4, pitch0=0.74, droop=0.22, wobble=0.12, rng=rng)
                s_key = f"secondary_limb_{bi}_{si}"
                wb.add_part(s_key, wb.loft(s_key, tube(sec, 0.088, 0.034, 7)), "PO:0025073", [0.88, 0.86, 0.82], 0.42, b_key)
                for ti in range(3):
                    taz = (saz + (ti - 1) * 0.62) % (2.0 * math.pi)
                    sec_bucket = int((taz / (2.0 * math.pi)) * 4) % 4
                    pt = sec[1 + ti]
                    sector_pts[sec_bucket].append(pt)
                    tips.append(pt)
        for sec_i in range(4):
            if sector_pts[sec_i]:
                wb.add_part(f"weeping_foliar_curtain_{sec_i}", wb.instance(f"curtain_{sec_i}", sector_protos[sec_i], sector_pts[sec_i], 1.0), "PO:0025034", [0.24, 0.48, 0.28], 0.48, "ghost_white_trunk")
        bud = wb.revolve("umbel_bud", [(0.002, 0.0), (0.055, 0.035), (0.068, 0.09), (0.002, 0.13)], 8)
        wb.add_part("flower_umbels", wb.instance("umbels", bud, tips[::2], 1.0), "PO:0009049", [0.96, 0.94, 0.78], 0.50, "ghost_white_trunk")

    elif arch in ("grafted_citrus", "grafted_apple"):
        is_citrus = arch == "grafted_citrus"
        collar_r = 0.11
        emit_root_architecture(wb, rng, R, W * 0.45, collar_r, c_root=(0.38, 0.27, 0.16))
        gy = spec["graft_collar_height_m"]
        # Rootstock shank (0..gy) + explicit swollen PO:0009008 graft-union collar + scion trunk
        wb.add_part("rootstock_shank", wb.loft("rootstock", tube([(0.0, -0.02, 0.0), (0.0, gy, 0.0)], collar_r, collar_r * 0.90, 10)), "PO:0009047", [0.36, 0.28, 0.18], 0.78, "taproot_core")
        graft_prof = [(collar_r * 0.88, gy - 0.03), (collar_r * 1.18, gy), (collar_r * 1.14, gy + 0.035), (collar_r * 0.84, gy + 0.065)]
        wb.add_part("graft_union_collar", wb.revolve("graft_collar", graft_prof, 14), "PO:0009008", [0.46, 0.35, 0.22], 0.82, "rootstock_shank")
        scion_top = 1.25 if is_citrus else 1.40
        wb.add_part("scion_trunk", wb.loft("scion_trunk", tube([(0.0, gy + 0.05, 0.0), (0.02, 0.75, 0.01), (0.0, scion_top, 0.0)], collar_r * 0.84, collar_r * 0.64, 10)), "PO:0009047", [0.42, 0.34, 0.24], 0.72, "graft_union_collar")
        fruit_pts, blossom_pts = [], []
        for bi in range(5):
            az = 2.0 * math.pi * bi / 5.0 + 0.3
            bough = grow_arc((0.0, scion_top - 0.12 + 0.04 * bi, 0.0), az, 1.45, 5, pitch0=0.82 if not is_citrus else 0.72, droop=0.18, wobble=0.10, rng=rng)
            b_key = f"scaffold_bough_{bi}"
            wb.add_part(b_key, wb.loft(b_key, tube(bough, 0.058, 0.026, 8)), "PO:0025073", [0.40, 0.32, 0.22], 0.70, "scion_trunk")
            for si in range(3):
                saz = az + (si - 1) * 0.70
                sec = grow_arc(bough[2 + (si % 3)], saz, 0.92, 4, pitch0=0.75, droop=0.25, rng=rng)
                s_key = f"fruiting_limb_{bi}_{si}"
                wb.add_part(s_key, wb.loft(s_key, tube(sec, 0.025, 0.011, 6)), "PO:0025073", [0.36, 0.32, 0.20], 0.68, b_key)
                fruit_pts.append(add(sec[2], (0.0, -0.055, 0.0)))
                for ti in range(2):
                    taz = saz + (ti - 0.5) * 0.85
                    tip = emit_terminal_foliar_spray(
                        wb, rng, sec[2 + ti], taz, s_key, f"{bi}_{si}_{ti}",
                        twig_len=0.46, leaf_len=0.18, leaf_w=0.048, n_leaves=9,
                        c_twig=[0.30, 0.42, 0.20], c_leaf=spec["tint"], leaf_style="broad", pendulous=False
                    )
                    blossom_pts.append(tip)
        fr_col = [0.95, 0.52, 0.08] if is_citrus else [0.84, 0.16, 0.14]
        fr_r = 0.046 if is_citrus else 0.044
        fr_prof = [(0.001, -fr_r), (fr_r * 0.85, -fr_r * 0.65), (fr_r, 0.0), (fr_r * 0.85, fr_r * 0.65), (0.001, fr_r * 0.92)]
        wb.add_part("orchard_fruits", wb.instance("fruits", wb.revolve("fruit_p", fr_prof, 14), fruit_pts, 1.0), "PO:0009001", fr_col, 0.34, "scion_trunk")
        bl_col = [0.98, 0.98, 0.94] if is_citrus else [0.98, 0.84, 0.88]
        bl_prof = [(0.001, 0.0), (0.016, 0.008), (0.022, 0.016), (0.001, 0.014)]
        wb.add_part("cultivar_blossoms", wb.instance("blossoms", wb.revolve("blossom_p", bl_prof, 10), blossom_pts[::2], 1.0), "PO:0009046", bl_col, 0.52, "scion_trunk")

    elif arch == "pinnate_tree":
        emit_root_architecture(wb, rng, R, W * 0.46, 0.30, c_root=(0.38, 0.28, 0.18))
        trunk = [(0.0, -0.04, 0.0), (0.06, 1.8, 0.03), (-0.04, 3.8, 0.05)]
        wb.add_part("trunk", wb.loft("trunk", tube(trunk, 0.32, 0.20, 11)), "PO:0009047", [0.46, 0.42, 0.36], 0.72, "taproot_core")
        pod_pts, raceme_pts = [], []
        for bi in range(5):
            az = 2.0 * math.pi * bi / 5.0 + 0.2
            bough = grow_arc((0.0, 3.3 + 0.2 * bi, 0.0), az, 3.6, 5, pitch0=0.76, droop=0.22, wobble=0.10, rng=rng)
            b_key = f"bough_{bi}"
            wb.add_part(b_key, wb.loft(b_key, tube(bough, 0.15, 0.065, 8)), "PO:0025073", [0.44, 0.40, 0.34], 0.70, "trunk")
            for si in range(3):
                saz = az + (si - 1) * 0.68
                sec = grow_arc(bough[2 + (si % 3)], saz, 2.0, 4, pitch0=0.80, droop=0.28, rng=rng)
                s_key = f"limb_{bi}_{si}"
                wb.add_part(s_key, wb.loft(s_key, tube(sec, 0.06, 0.022, 6)), "PO:0025073", [0.40, 0.38, 0.30], 0.68, b_key)
                pod_pts.append(add(sec[2], (0.0, -0.08, 0.0)))
                for ti in range(2):
                    tip = emit_terminal_foliar_spray(
                        wb, rng, sec[2 + ti], saz + (ti - 0.5) * 0.8, s_key, f"{bi}_{si}_{ti}",
                        twig_len=0.85, leaf_len=0.34, leaf_w=0.075, n_leaves=9,
                        c_twig=[0.34, 0.42, 0.24], c_leaf=spec["tint"], leaf_style="pinnate", pendulous=False
                    )
                    raceme_pts.append(tip)
        pod_p = wb.revolve("pongamia_pod", [(0.001, -0.06), (0.022, -0.03), (0.025, 0.01), (0.001, 0.05)], 8)
        wb.add_part("oilseed_pods", wb.instance("pods", pod_p, pod_pts, 1.0), "PO:0009001", [0.58, 0.42, 0.24], 0.74, "trunk")
        rac_p = wb.revolve("lilac_raceme", [(0.001, -0.08), (0.028, -0.04), (0.022, 0.02), (0.001, 0.05)], 10)
        wb.add_part("pea_racemes", wb.instance("racemes", rac_p, raceme_pts[::2], 1.0), "PO:0009049", [0.76, 0.58, 0.84], 0.56, "trunk")

    elif arch == "jatropha":
        emit_root_architecture(wb, rng, R, W * 0.44, 0.14, c_root=(0.46, 0.36, 0.24))
        wb.add_part("succulent_caudex", wb.loft("caudex", tube([(0.0, -0.03, 0.0), (0.02, 0.42, 0.01), (0.0, 0.95, 0.0)], 0.16, 0.095, 10, bulge=0.03)), "PO:0009047", [0.58, 0.56, 0.46], 0.62, "taproot_core")
        cap_pts = []
        for bi in range(5):
            az = 2.0 * math.pi * bi / 5.0 + 0.18
            br = grow_arc((0.0, 0.82 + 0.03 * bi, 0.0), az, 1.45, 5, pitch0=0.68, droop=0.10, rng=rng)
            b_key = f"stem_{bi}"
            wb.add_part(b_key, wb.loft(b_key, tube(br, 0.055, 0.024, 7)), "PO:0025073", [0.54, 0.54, 0.42], 0.62, "succulent_caudex")
            for fk in (-1, 1):
                faz = az + fk * 0.62
                sub_b = grow_arc(br[3], faz, 0.88, 4, pitch0=0.62, droop=0.12, rng=rng)
                s_key = f"fork_{bi}_{1 if fk>0 else 0}"
                wb.add_part(s_key, wb.loft(s_key, tube(sub_b, 0.026, 0.013, 6)), "PO:0025073", [0.46, 0.52, 0.34], 0.60, b_key)
                tip = emit_terminal_foliar_spray(
                    wb, rng, sub_b[-1], faz, s_key, f"{bi}_{1 if fk>0 else 0}",
                    twig_len=0.45, leaf_len=0.22, leaf_w=0.085, n_leaves=9,
                    c_twig=[0.38, 0.52, 0.24], c_leaf=spec["tint"], leaf_style="palmate", pendulous=False
                )
                cap_pts.append(tip)
        cap_p = wb.revolve("jatropha_capsule", [(0.001, -0.02), (0.018, 0.0), (0.019, 0.022), (0.001, 0.035)], 10)
        wb.add_part("oilseed_capsules", wb.instance("capsules", cap_p, cap_pts, 1.0), "PO:0009001", [0.68, 0.64, 0.22], 0.58, "succulent_caudex")

    elif arch == "bottlebrush":
        emit_root_architecture(wb, rng, R, W * 0.48, 0.12, c_root=(0.36, 0.25, 0.16))
        wb.add_part("lignotuber", wb.revolve("ligno", [(0.001, -0.06), (0.16, 0.0), (0.14, 0.12), (0.001, 0.18)], 12), "PO:0025031", [0.38, 0.30, 0.22], 0.84, "taproot_core")
        brush_pts = []
        for si in range(6):
            az = 2.0 * math.pi * si / 6.0 + 0.15
            stem = grow_arc((0.04 * math.cos(az), 0.10, 0.04 * math.sin(az)), az, 1.95, 6, pitch0=0.52, droop=0.28, wobble=0.10, rng=rng)
            s_key = f"stem_{si}"
            wb.add_part(s_key, wb.loft(s_key, tube(stem, 0.052, 0.018, 8)), "PO:0009047", [0.40, 0.33, 0.25], 0.78, "lignotuber")
            for bi in range(2):
                baz = az + (bi - 0.5) * 0.72
                br = grow_arc(stem[3 + bi], baz, 0.95, 4, pitch0=0.68, droop=0.32, rng=rng)
                b_key = f"branch_{si}_{bi}"
                wb.add_part(b_key, wb.loft(b_key, tube(br, 0.020, 0.008, 6)), "PO:0025073", [0.42, 0.35, 0.26], 0.74, s_key)
                tip = emit_terminal_foliar_spray(
                    wb, rng, br[-1], baz, b_key, f"{si}_{bi}",
                    twig_len=0.42, leaf_len=0.095, leaf_w=0.012, n_leaves=12,
                    c_twig=[0.46, 0.38, 0.28], c_leaf=spec["tint"], leaf_style="broad", pendulous=False
                )
                brush_pts.append(tip)
        # Bristling crimson bottlebrush cylindrical spikes
        sp_secs = []
        for y_u in (-0.06, -0.03, 0.0, 0.03, 0.06):
            sec = []
            for j in range(18):
                ang = 2.0 * math.pi * j / 18
                rr = 0.036 if j % 2 == 0 else 0.014
                sec.append([round(rr * math.cos(ang), 4), round(y_u, 4), round(rr * math.sin(ang), 4)])
            sp_secs.append(sec)
        wb.add_part("crimson_spikes", wb.instance("spikes", wb.loft("spike_p", sp_secs, "linear"), brush_pts, 1.0), "PO:0009049", [0.86, 0.12, 0.16], 0.62, "lignotuber")

    elif arch == "grasstree":
        emit_root_architecture(wb, rng, R, W * 0.45, 0.18, c_root=(0.34, 0.24, 0.15))
        caudex = [(0.0, -0.04, 0.0), (0.02, 0.55, 0.01), (-0.01, 1.15, 0.02)]
        wb.add_part("charred_caudex", wb.loft("caudex", tube(caudex, 0.22, 0.19, 12)), "PO:0009047", [0.14, 0.12, 0.11], 0.90, "taproot_core")
        skirt_prof = [(0.18, 0.72), (0.46, 0.88), (0.42, 1.08), (0.19, 1.16)]
        wb.add_part("senescent_skirt", wb.revolve("skirt", skirt_prof, 16), "PO:0025034", [0.46, 0.34, 0.20], 0.85, "charred_caudex")
        for i in range(64):
            az = i * 2.39996
            u = i / 64.0
            phi0 = 0.12 + 1.35 * u
            droop = 0.35 + 0.85 * u
            pts = grow_arc((0.08 * math.cos(az), 1.14, 0.08 * math.sin(az)), az, 0.92 * rng.uniform(0.88, 1.08), 6, pitch0=phi0, droop=droop, rng=rng)
            w_fn = lambda t: 0.007 * (1.0 - 0.65 * t) + 0.0015
            wb.add_part(f"crown_leaf_{i}", wb.loft(f"xlf_{i}", oriented_blade(pts, w_fn, thick=0.003, fold=0.25), "linear"), "PO:0025034", [0.22, 0.48, 0.18], 0.52, "charred_caudex")
        scape = [(0.0, 1.15, 0.0), (0.01, 2.05, 0.01), (0.0, 3.18, 0.0)]
        wb.add_part("flower_scape", wb.loft("scape", tube(scape, 0.032, 0.022, 9)), "PO:0025022", [0.36, 0.26, 0.16], 0.72, "charred_caudex")
        spike = [(0.0, 2.15, 0.0), (0.0, 3.16, 0.0)]
        wb.add_part("nectar_spike", wb.loft("spike", tube(spike, 0.052, 0.038, 12)), "PO:0009049", [0.94, 0.92, 0.78], 0.68, "flower_scape")

    else:  # saltbush
        emit_root_architecture(wb, rng, R, W * 0.48, 0.10, c_root=(0.44, 0.34, 0.22))
        wb.add_part("basal_crown", wb.revolve("crown", [(0.001, -0.05), (0.14, 0.0), (0.11, 0.14), (0.001, 0.18)], 10), "PO:0025031", [0.48, 0.44, 0.38], 0.82, "taproot_core")
        bract_pts = []
        for si in range(7):
            az = 2.0 * math.pi * si / 7.0 + 0.2
            st = grow_arc((0.04 * math.cos(az), 0.08, 0.04 * math.sin(az)), az, 1.35, 5, pitch0=0.68, droop=0.18, wobble=0.12, rng=rng)
            s_key = f"woody_stem_{si}"
            wb.add_part(s_key, wb.loft(s_key, tube(st, 0.036, 0.014, 7)), "PO:0009047", [0.54, 0.52, 0.46], 0.78, "basal_crown")
            for bi in range(2):
                baz = az + (bi - 0.5) * 0.85
                br = grow_arc(st[2 + bi], baz, 0.72, 3, pitch0=0.72, droop=0.14, rng=rng)
                b_key = f"branch_{si}_{bi}"
                wb.add_part(b_key, wb.loft(b_key, tube(br, 0.015, 0.007, 5)), "PO:0025073", [0.58, 0.60, 0.54], 0.76, s_key)
                tip = emit_terminal_foliar_spray(
                    wb, rng, br[-1], baz, b_key, f"{si}_{bi}",
                    twig_len=0.38, leaf_len=0.055, leaf_w=0.024, n_leaves=12,
                    c_twig=[0.60, 0.64, 0.58], c_leaf=spec["tint"], leaf_style="broad", pendulous=False
                )
                bract_pts.append(tip)
        br_p = wb.revolve("fruiting_bract", [(0.001, -0.015), (0.022, 0.0), (0.018, 0.025), (0.001, 0.038)], 8)
        wb.add_part("fruiting_bracteoles", wb.instance("bracts", br_p, bract_pts, 1.0), "PO:0009001", [0.78, 0.68, 0.36], 0.72, "basal_crown")

    pdefs = []
    for key, var, po, rgb, rough, parent in wb.parts:
        par = f'parent:"{parent}",' if parent else ""
        rgba = [round(c, 3) for c in rgb] + [1.0]
        pdefs.append(f'{{key:"{key}",{par}mesh:{var},semantic_id:"{po}#{key}",color:{fmt(rgba)},roughness:{round(rough,2)},metallic:0.0,shading:"smooth"}}')
    wb.lines.append(f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{wb.title}",parts:[{",".join(pdefs)}]}});\n')
    return "\n".join(wb.lines)


def build_augmented_prefix(slug: str, spec: dict, rng: random.Random) -> str:
    """Preserve existing ECO-WP-* root/trunk/limb .vibe up through `let assembly = ...;`
    (idempotently stripping any prior `_aug_` spray injections)."""
    vibe_path = ECO / slug / "source" / f"{slug}.vibe"
    orig = vibe_path.read_text(encoding="utf-8")
    # Strip any prior injected _aug_ loft/assembly/instance lines and part entries idempotently
    orig = re.sub(r'^let\s+(?:m_(?:twig|twiglet|leaf|aug_curtain)_aug_|spray_asm_aug_)[^\n]*\n', '', orig, flags=re.M)
    orig = re.sub(r',\s*\{\s*key:\s*"(?:terminal_shoot|twiglet|leaf|weeping_foliar_curtain)_aug_[^"]*"[^\n]*\}', '', orig)
    # Cut right after `sweep_assembly_profile` closing `});`
    m_asm = re.search(r'let\s+assembly\s*=\s*capability\.invoke\("hypermedia\.manifold\.sweep_assembly_profile",\s*\{.*?\n\}\);', orig, re.S)
    if not m_asm:
        raise RuntimeError(f"Could not locate sweep_assembly_profile in {vibe_path}")
    prefix = orig[:m_asm.end()]

    if not spec.get("inject_sprays"):
        return prefix + "\n"

    # Extract exact terminal coordinates from authored quat_twig_* and tert_branchlet_* lofts!
    tip_pts = []
    for m_tw in re.finditer(r'let\s+(?:quat_twig|tert_branchlet)_\d+\s*=\s*capability\.invoke\("hypermedia\.manifold\.loft",\s*\{(.*?)\n\}\);', orig[:m_asm.start()], re.S):
        body = m_tw.group(1)
        m_sec = re.search(r'sections:\s*(\[\[\[.*?\]\]\])', body, re.S)
        if m_sec:
            secs_arr = json.loads(m_sec.group(1))
            for ring_pts in (secs_arr[-1], secs_arr[len(secs_arr) // 2]):
                cx = sum(p[0] for p in ring_pts) / len(ring_pts)
                cy = sum(p[1] for p in ring_pts) / len(ring_pts)
                cz = sum(p[2] for p in ring_pts) / len(ring_pts)
                if cy > 5.0:
                    tip_pts.append((cx, cy, cz))

    wb = WoodyBuilder(slug, spec["common"])
    wb.lines = []
    sector_protos = []
    for sec_i in range(4):
        sec_az = sec_i * (math.pi / 2.0) + 0.35
        sub_wb = WoodyBuilder(slug, f"spray_aug_{sec_i}")
        sub_wb.lines = []
        emit_terminal_foliar_spray(
            sub_wb, rng, (0.0, 0.0, 0.0), sec_az, None, f"aug_p{sec_i}",
            twig_len=1.65, leaf_len=0.82, leaf_w=0.135, n_leaves=18,
            c_twig=[0.58, 0.34, 0.24], c_leaf=spec["tint"], leaf_style="falcate", pendulous=True
        )
        wb.lines.extend(sub_wb.lines)
        sp_parts = []
        for k_p, v_p, po_p, rgb_p, r_p, _ in sub_wb.parts:
            sp_parts.append(f'{{key:"{k_p}",mesh:{v_p},semantic_id:"{po_p}#{k_p}",color:{fmt([round(c,3) for c in rgb_p]+[1.0])},roughness:{r_p},metallic:0.0,shading:"smooth"}}')
        wb.lines.append(f'let spray_asm_aug_{sec_i} = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"spray_aug_{sec_i}",parts:[{",".join(sp_parts)}]}});\n')
        sector_protos.append(f"spray_asm_aug_{sec_i}.mesh")

    sector_pts = [[] for _ in range(4)]
    for pt in tip_pts:
        az = math.atan2(pt[2], pt[0]) % (2.0 * math.pi)
        sec_bucket = int((az / (2.0 * math.pi)) * 4) % 4
        sector_pts[sec_bucket].append(pt)
    for sec_i in range(4):
        if sector_pts[sec_i]:
            v_inst = wb.instance(f"aug_curtain_{sec_i}", sector_protos[sec_i], sector_pts[sec_i], 1.0)
            wb.add_part(f"weeping_foliar_curtain_aug_{sec_i}", v_inst, "PO:0025034", spec["tint"], 0.46, None)

    extra_parts = []
    for key, var, po, rgb, rough, parent in wb.parts:
        par = f', parent: "{parent}"' if parent else ""
        rgba = [round(c, 3) for c in rgb] + [1.0]
        extra_parts.append(f'        {{ key: "{key}"{par}, mesh: {var}, semantic_id: "{po}#{key}", color: {fmt(rgba)}, roughness: {round(rough,2)}, metallic: 0.0, shading: "smooth" }}')

    # Insert wb.lines right before `let assembly =` and append extra_parts inside `parts: [ ... ]`
    asm_block = m_asm.group(0)
    idx_close = asm_block.rfind("]")
    augmented_asm = asm_block[:idx_close].rstrip() + ",\n" + ",\n".join(extra_parts) + "\n    " + asm_block[idx_close:]
    return orig[:m_asm.start()] + "\n".join(wb.lines) + "\n" + augmented_asm + "\n"


def seal_woody_species(slug: str, spec: dict):
    us = slug.replace("-", "_")
    repo = ECO / slug
    iri = f"https://ecopunk.org/entity/taxa/{slug}"
    bio_path = PIPE / "sources" / f"{slug}.json"
    bio = json.loads(bio_path.read_text(encoding="utf-8")) if bio_path.exists() else {}
    sm = bio.get("summary", {})
    sci_full = sm.get("gbif_scientific_name") or spec["query_name"]
    family = sm.get("family") or "Plantae"
    order_name = sm.get("order") or "Angiospermae"
    apc_url = sm.get("apc_taxon_concept") or f"https://bie.ala.org.au/search?q={spec['query_name'].replace(' ', '+')}"
    gbif_key = sm.get("gbif_usage_key") or 0
    ala_occ = sm.get("ala_total_occurrences") or 0

    for sub_ in ("source", "ontology", ".synth", "dossier", "previews"):
        (repo / sub_).mkdir(parents=True, exist_ok=True)
    old_art = repo / "ontology" / "artefact.n3"
    if old_art.exists():
        old_art.unlink()
    stage = repo / ".synth" / "stage"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True, exist_ok=True)

    rng = random.Random(int(hashlib.sha256(slug.encode()).hexdigest()[:12], 16))
    prefix_vibe = build_reauthored_woody(slug, spec, rng) if spec["mode"] == "reauthor" else build_augmented_prefix(slug, spec, rng)

    H = spec["height_m"]
    W = spec["width_m"]
    R = spec["root_m"]
    M = spec["mass_kg"]
    tint = spec["tint"]
    seed = int(hashlib.sha256(slug.encode()).hexdigest()[:6], 16) % 99991
    lat, lon, elev = spec["site"]

    env_xy = round(max(W * 2.5, 4.0), 2)
    env_h = round(max((H + R) * 2.2, 6.0), 2)
    env_m_lo = round(max(1.0, M * 0.2), 2)
    env_m_hi = round(M * 3.0, 2)

    graft_joint_vibe = ""
    graft_bind_vibe = ""
    if spec["dom"] == "grafted_chimera_cultivar":
        gy = spec["graft_collar_height_m"]
        graft_joint_vibe = f'        {{ iri: "{iri}#joint_graft_union_collar", parent: 0, swing_twist_rad: [0.04, 0.04, -0.02, 0.02], solver_regime: 0, bone_length_m: {gy}, segment_mass_kg: {round(M*0.08,2)}, epistemic_tier: 1, confidence_q8: 245 }},\n'
        graft_bind_vibe = f'    {{ iri: "{iri}#joint_graft_union_collar", world_position_m: [0.0, {gy}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},\n'

    trunk_parent = 1 if spec["dom"] == "grafted_chimera_cultivar" else 0
    bough_idx = trunk_parent + 5  # after collar, [graft], taproot_mid, taproot_tip, lat_e, lat_w, trunk_mid

    tail_vibe = f"""
let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{
    mesh: assembly.mesh, mode: "decimate", target_triangles: 4800, max_error: 0.015
}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{
    mesh: frame_mesh, iterations: 4
}});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{
    mesh: frame_mesh, uvs: unwrapped.uvs
}});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 512, seed: {seed}, tint: [{tint[0]:.3f}, {tint[1]:.3f}, {tint[2]:.3f}], contrast: 0.28, relief: 0.005,
    bands: [18, 3], band_strength: 0.36, roughness: 0.56, metallic: 0.0
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [{tint[0]:.3f}, {tint[1]:.3f}, {tint[2]:.3f}],
    roughness: 0.56, metallic: 0.0, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
}});

let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh,
    source_10d: unwrapped.container_10d,
    tangents: mikkt.tangents,
    bsdf_graph: bsdf.bsdf_json,
    colour_map: surface_pbr_set.colour,
    normal_map: surface_pbr_set.normal,
    orm_map: surface_pbr_set.orm,
    albedo: surface_maps.colour,
    entity_iri: "{iri}",
    topology: true,
    spatial_index: true
}});

// Dual Subterranean Root-Horizon SKL2 + Woody Trunk/Bough/Perch Canopy SKL2 Rig
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{
    source: pbr_base,
    joints: [
        {{ iri: "{iri}#joint_root_collar", swing_twist_rad: [0.05, 0.05, -0.03, 0.03], solver_regime: 0, bone_length_m: 0.15, segment_mass_kg: {round(M*0.22,2)}, epistemic_tier: 2, confidence_q8: 235 }},
{graft_joint_vibe}        {{ iri: "{iri}#joint_taproot_mid", parent: 0, swing_twist_rad: [0.28, 0.28, -0.12, 0.12], solver_regime: 1, bone_length_m: {round(R*0.5,3)}, segment_mass_kg: {round(M*0.10,2)}, epistemic_tier: 2, confidence_q8: 225 }},
        {{ iri: "{iri}#joint_taproot_tip", parent: {trunk_parent + 1}, swing_twist_rad: [0.35, 0.35, -0.15, 0.15], solver_regime: 1, bone_length_m: {round(R*0.5,3)}, segment_mass_kg: {round(M*0.06,2)}, epistemic_tier: 2, confidence_q8: 220 }},
        {{ iri: "{iri}#joint_lateral_root_e", parent: 0, swing_twist_rad: [0.35, 0.35, -0.15, 0.15], solver_regime: 1, bone_length_m: {round(W*0.35,3)}, segment_mass_kg: {round(M*0.07,2)}, epistemic_tier: 2, confidence_q8: 220 }},
        {{ iri: "{iri}#joint_lateral_root_w", parent: 0, swing_twist_rad: [0.35, 0.35, -0.15, 0.15], solver_regime: 1, bone_length_m: {round(W*0.35,3)}, segment_mass_kg: {round(M*0.07,2)}, epistemic_tier: 2, confidence_q8: 220 }},
        {{ iri: "{iri}#joint_trunk_mid", parent: {trunk_parent}, swing_twist_rad: [0.18, 0.18, -0.08, 0.08], solver_regime: 1, bone_length_m: {round(H*0.45,3)}, segment_mass_kg: {round(M*0.24,2)}, epistemic_tier: 2, confidence_q8: 235 }},
        {{ iri: "{iri}#joint_bough_perch_e", parent: {bough_idx}, swing_twist_rad: [0.42, 0.42, -0.20, 0.20], solver_regime: 1, bone_length_m: {round(W*0.32,3)}, segment_mass_kg: {round(M*0.08,2)}, epistemic_tier: 2, confidence_q8: 230 }},
        {{ iri: "{iri}#joint_bough_perch_w", parent: {bough_idx}, swing_twist_rad: [0.42, 0.42, -0.20, 0.20], solver_regime: 1, bone_length_m: {round(W*0.32,3)}, segment_mass_kg: {round(M*0.08,2)}, epistemic_tier: 2, confidence_q8: 230 }},
        {{ iri: "{iri}#joint_canopy_apex", parent: {bough_idx}, swing_twist_rad: [0.55, 0.55, -0.25, 0.25], solver_regime: 1, bone_length_m: {round(H*0.48,3)}, segment_mass_kg: {round(M*0.08,2)}, epistemic_tier: 2, confidence_q8: 230 }}
    ]
}});

let rig_binds = [
    {{ iri: "{iri}#joint_root_collar", world_position_m: [0.0, 0.0, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
{graft_bind_vibe}    {{ iri: "{iri}#joint_taproot_mid", world_position_m: [0.0, {round(-R*0.48,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_taproot_tip", world_position_m: [0.0, {round(-R*0.92,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_lateral_root_e", world_position_m: [{round(W*0.28,3)}, {round(-R*0.32,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_lateral_root_w", world_position_m: [{round(-W*0.28,3)}, {round(-R*0.32,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_trunk_mid", world_position_m: [0.0, {round(H*0.42,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_bough_perch_e", world_position_m: [{round(W*0.26,3)}, {round(H*0.68,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_bough_perch_w", world_position_m: [{round(-W*0.26,3)}, {round(H*0.68,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_canopy_apex", world_position_m: [0.0, {round(H*0.92,3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }}
];

let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {round(max(0.45, (H + R) * 0.22), 3)}, actor_group_iri: "{iri}#joint_root_collar", context_iri: "{iri}"
}});

let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {round(max(0.45, (H + R) * 0.22), 3)}, actor_group_iri: "{iri}#joint_root_collar", context_iri: "{iri}",
    morph_targets: [
        {{
            iri: "{iri}#morph_browsed_or_harvested_canopy",
            deltas: [
                {{ vertex: 0, position_m: [0.0, {round(-0.04 * H, 4)}, 0.0] }},
                {{ vertex: 1, position_m: [0.015, {round(-0.03 * H, 4)}, 0.0] }}
            ]
        }},
        {{
            iri: "{iri}#morph_bough_perch_deflection",
            deltas: [
                {{ vertex: 2, position_m: [0.0, {round(-0.025 * H, 4)}, 0.0] }},
                {{ vertex: 3, position_m: [0.0, {round(-0.020 * H, 4)}, 0.0] }}
            ]
        }}
    ]
}});

let pheno_lo = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 4, step_s: 0.02, mass_kg: {round(M * 0.88, 2)}, rest_height_m: {round(H, 2)}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: {round(-0.04 * H, 4)}, initial_spring_velocity_m_s: 0.0
}});
let pheno_hi = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 4, step_s: 0.02, mass_kg: {round(M * 1.12, 2)}, rest_height_m: {round(H, 2)}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: {round(0.05 * H, 4)}, initial_spring_velocity_m_s: 0.0
}});

let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{ length_m: [0.20, {env_xy}], width_m: [0.20, {env_xy}], height_m: [0.30, {env_h}], mass_kg: [{env_m_lo}, {env_m_hi}] }},
    frame_mass_kg: {M},
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: {M} }},
        {{ mesh: pheno_lo.mesh, mass_kg: {round(M * 0.88, 2)} }},
        {{ mesh: pheno_hi.mesh, mass_kg: {round(M * 1.12, 2)} }}
    ],
    mode_count: 2,
    affordances: [
        {{ action_iri: "{iri}#act_arboreal_perch", anchor_joint_iri: "{iri}#joint_bough_perch_e", capability_iri: "https://ecopunk.org/ontology/biosphere#ArborealPerchAndBrowse", topic_iri: "https://ecopunk.org/topic/bough_perch_impulse", category: "physical" }},
        {{ action_iri: "{iri}#act_harvest_or_browse", anchor_joint_iri: "{iri}#joint_canopy_apex", capability_iri: "https://ecopunk.org/ontology/biosphere#CanopyBrowseOrHarvest", topic_iri: "https://ecopunk.org/topic/canopy_harvested", category: "biological" }},
        {{ action_iri: "{iri}#act_clamp_root_horizon", anchor_joint_iri: "{iri}#joint_taproot_tip", capability_iri: "https://ecopunk.org/ontology/biosphere#SubterraneanRootBoundaryIK", topic_iri: "https://ecopunk.org/topic/root_horizon_clamped", category: "sensing" }}
    ],
    developmental_keyframes: [
        {{ age_days: 30.0, stage: 0, crown_scale: 0.05, trunk_scale: 0.05, lai_multiplier: 0.03 }},
        {{ age_days: 730.0, stage: 1, crown_scale: 0.36, trunk_scale: 0.38, lai_multiplier: 0.42 }},
        {{ age_days: 3650.0, stage: 2, crown_scale: 1.00, trunk_scale: 1.00, lai_multiplier: 1.00 }},
        {{ age_days: 18250.0, stage: 3, crown_scale: 1.12, trunk_scale: 1.24, lai_multiplier: 0.68 }},
        {{ age_days: 29200.0, stage: 4, crown_scale: 0.78, trunk_scale: 1.20, lai_multiplier: 0.02 }}
    ]
}});

let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [
        {{
            graph_iri: "{iri}#root_dripline_and_perch_sockets",
            role: "SemanticOverlay",
            morphology: "DirectedMultigraph",
            anchors: [
                {{ domain: "Vertex", cell_index: 0 }},
                {{ domain: "Vertex", cell_index: 1 }},
                {{ domain: "Vertex", cell_index: 2 }}
            ],
            edges: []
        }}
    ]
}});

let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 1200, max_error: 0.035 }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 260, max_error: 0.095 }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});

let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [{lat}, {lon}], base_elevation_m: {elev}, grid_side: 16, record_mode: "strata",
    strokes: [
        {{ op: "raise", x: 8.0, y: 8.0, radius: 5.5, strength: 0.22, falloff: "gaussian" }},
        {{ op: "smooth", x: 8.0, y: 8.0, radius: 7.0, strength: 0.30, falloff: "gaussian" }}
    ]
}});

let prospect = capability.invoke("hypermedia.electromagnetics.synthesize_prospect_leaf_emf", {{
    chlorophyll_ug_cm2: {spec['chl']}, carotenoid_ug_cm2: {round(spec['chl']*0.22,2)}, anthocyanin_ug_cm2: 2.2,
    water_ewt_g_cm2: 0.018, dry_matter_lma_g_cm2: {round(spec['lma']*0.0001,5)}, mesophyll_n: 1.72,
    cuticle_ior: 1.49, cuticle_roughness: 0.28
}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [{round(-W*0.6,2)}, {round(-R*0.8,2)}, {round(-W*0.6,2)}], voxel_size: {round(max(0.25, W*0.4),2)}, grid_dims: [3, 3, 3], epoch_s: 1732060800.0,
    sources: [
        {{ position: [0.0, {round(0.65*H,2)}, 0.0], e_amplitude: [2.8, 4.2, 1.6], wavelength_nm: 550.0, phase: 0.0, stokes: [0.18, 0.06, 0.0] }},
        {{ position: [0.0, {round(0.88*H,2)}, 0.0], e_amplitude: [4.0, 3.1, 1.8], wavelength_nm: 850.0, phase: 0.35, stokes: [0.28, 0.10, 0.0] }}
    ],
    dipoles: [
        {{ position: [0.0, {round(-0.4*R,2)}, 0.0], dipole_moment: [0.018, 0.032, -0.012], carrier_hz: 14.0, potential_v: -0.062, label: "mycorrhizal_rhizosphere_14hz" }}
    ],
    constitutive: {{ epsilon_r: 13.4, mu_r: 1.0, conductivity_s_per_m: 0.058, model: "woody_canopy_prospect_par_nir", label: "{sci_full} PROSPECT canopy & rhizosphere EMF" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "z", slice_index: 1, width: 256, height: 256, exposure: 1.5 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});

let mut asset = {{ files: [
    {{ key: "{slug}.10d", resource: eont_10d.container_10d }},
    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},
    {{ key: "{slug}-skinned.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod0.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod1.10d", resource: lod1_10d }},
    {{ key: "lods/lod2.10d", resource: lod2_10d }},
    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},
    {{ key: "{slug}-substrate.m64", resource: substrate_m64 }},
    {{ key: "{slug}-field.emf", resource: field_emf }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "foliage-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "foliage-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "foliage-orm.png", resource: surface_pbr_set.orm }}
] }};
"""
    (repo / "source" / f"{slug}.vibe").write_text(prefix_vibe + tail_vibe, encoding="utf-8")

    # source/actuation.vibe
    actuation_vibe = f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {sci_full} ({spec['common']}) — Sloped-Terrain Root IK, Wind Sway, Arboreal Perch & Harvest
pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y_collar: f64, terrain_slope_x: f64, bedrock_depth_m: f64) {{
    let max_d = clamp(bedrock_depth_m - 0.12, 0.35, {round(R*1.2,3)});
    let east_ground = terrain_y_collar + terrain_slope_x * {round(W*0.28,3)};
    let west_ground = terrain_y_collar - terrain_slope_x * {round(W*0.28,3)};
    return {{
        joint_root_collar_y: terrain_y_collar,
        joint_taproot_mid_y: terrain_y_collar - max_d * 0.48,
        joint_taproot_tip_y: terrain_y_collar - max_d,
        joint_lateral_root_e_y: east_ground - clamp({round(R*0.32,3)}, 0.12, max_d * 0.65),
        joint_lateral_root_w_y: west_ground - clamp({round(R*0.32,3)}, 0.12, max_d * 0.65)
    }};
}}

pure fn on_tick(wind_speed_ms: f64, time_s: f64, perch_load_kg: f64, browsed_ratio: f64) {{
    let two_pi = 6.283185307179586;
    let w = clamp(wind_speed_ms / 18.0, 0.0, 1.0);
    let f0 = {spec['sway_hz']};
    return {{
        bough_sway_rad: w * 0.16 * math.sin(two_pi * f0 * time_s),
        foliar_spray_flutter_rad: w * 0.24 * math.sin(two_pi * (f0 * 3.4) * time_s + 0.6),
        morph_bough_perch_deflection: clamp(perch_load_kg / 8.0, 0.0, 1.0),
        morph_browsed_or_harvested_canopy: clamp(browsed_ratio, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(canopy_lai: f64, fruit_load_kg: f64, soil_moisture: f64) {{
    return {{
        taxon_iri: "{iri}",
        domestication_status: "{spec['dom']}",
        canopy_lai: canopy_lai,
        fruit_load_kg: fruit_load_kg,
        soil_moisture: soil_moisture
    }};
}}

let sample = on_tick(7.5, 1.4, 1.2, 0.1);
"""
    (repo / "source" / "actuation.vibe").write_text(actuation_vibe, encoding="utf-8")

    # manifest.q42.yaml + ontology
    graft_yaml = ""
    graft_n3 = ""
    if spec["dom"] == "grafted_chimera_cultivar":
        graft_yaml = f'graft_chimera:\n  rootstock: {json.dumps(spec["rootstock_taxon"])}\n  graft_union_organ: "PO:0009008"\n  graft_collar_height_m: {spec["graft_collar_height_m"]}\n  scion_cultivar: {json.dumps(sci_full)}\n'
        graft_n3 = f'    ecopunk:hasRootstock {json.dumps(spec["rootstock_taxon"])} ;\n    ecopunk:hasGraftUnionOrgan <http://purl.obolibrary.org/obo/PO_0009008> ;\n    ecopunk:graftUnionHeightM "{spec["graft_collar_height_m"]}"^^xsd:double ;\n'

    manifest_yaml = f"""---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
  ecopunk: "https://ecopunk.org/ontology/biosphere#"
  dwc: "http://rs.tdwg.org/dwc/terms/"
  po: "http://purl.obolibrary.org/obo/PO_"
  dct: "http://purl.org/dc/terms/"
"@id": "{iri}"
"@type":
  - "HypermediaAssetManifest"
  - "SpeciesEmbodiment"
  - "ecopunk:TaxonEmbodiment"
schema_version: "yaml-ld-q42/v2"
name: {json.dumps(slug)}
slug: {json.dumps(slug)}
title: {json.dumps(f"{sci_full} ({spec['common']})")}
did: "did:q42:taxon:{us}"
domain: "biosphere"
domestication_status: "{spec['dom']}"
epistemic_zone: "empirical"
embodiment_mode: "holographic_10d_v2"
fiction: false
quality_profile: "production16"
export_ai_tools: true
dct:creator: "Timothy Charles Holborn"
dct:license: "https://creativecommons.org/licenses/by-nc-nd/4.0/"
{graft_yaml}biodiversity_identifiers:
  scientific_name: {json.dumps(sci_full)}
  family: {json.dumps(family)}
  order: {json.dumps(order_name)}
  apc_concept_iri: {json.dumps(apc_url)}
  gbif_usage_key: {gbif_key}
  ala_occurrence_count: {ala_occ}
  austraits_doi: "https://doi.org/10.1038/s41597-021-01006-6"
dimensions_si:
  height_m: {H}
  canopy_width_m: {W}
  root_depth_m: {R}
  frame_mass_kg: {M}
  leaf_mass_per_area_g_m2: {spec['lma']}
  seed_dry_mass_mg: {spec['seed_mg']}
twin_family_manifest:
  sex_morphs: ["Hermaphroditic", "Monoecious", "DioeciousMale", "DioeciousFemale"]
  lifecycle_stages:
    - stage: "SeedOrSpore"
      age_days: 30.0
      scale: 0.05
    - stage: "Juvenile"
      age_days: 730.0
      scale: 0.36
    - stage: "Adult"
      age_days: 3650.0
      scale: 1.00
    - stage: "Senescent"
      age_days: 18250.0
      scale: 1.12
    - stage: "Deceased"
      age_days: 29200.0
      scale: 0.78
  procedural_seed_cohorts: [101, 202, 303, 404, 505]
representation_profiles:
  - id: "film"
    resource: "dist/{slug}-pbr.10d"
  - id: "open_world_game"
    resource: "dist/lods/lod0.10d"
  - id: "cartoon"
    resource: "dist/lods/lod1.10d"
multiscale_strata:
  L0_Continuum: "slga_rhizosphere_water_table_and_bedrock_horizon_m64"
  L1_RigidArticulated: "skl2_subterranean_root_horizon_and_pipe_model_canopy_rig"
  L2_SoftBodyFluid: "xpbd_terminal_foliar_spray_wind_and_perch_impulse"
  L3_MolecularChemical: "terpenoids_lignin_cellulose_lma_{int(spec['lma'])}"
  L4_CellularBiological: "cambium_xylem_phloem_and_mycorrhizal_hartig_net"
  L5_EcologicalGeomorphic: "{spec['fire']}"
  L6_QuantumPhysics: "prospect_psii_exciton_coherence_par_nir_canopy_transfer"
"""
    (repo / "manifest.q42.yaml").write_text(manifest_yaml, encoding="utf-8")

    (repo / "synth.project.json").write_text(json.dumps({
        "schema": "synth.project/v1", "name": slug, "domain": "biosphere", "fiction": False,
        "quality_profile": "production16", "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe", "manifest": "manifest.q42.yaml"
    }, indent=2), encoding="utf-8")

    index_n3 = f"""@prefix qualia: <https://qualiadb.org/ontology/> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{iri}>
    a ecopunk:TaxonEmbodiment ;
    dct:title {json.dumps(f"{sci_full} ({spec['common']})")} ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    ecopunk:domesticationStatus "{spec['dom']}" ;
    qualia:stratumL0 "slga_rhizosphere_water_table_and_bedrock_horizon_m64" ;
    qualia:stratumL1 "skl2_subterranean_root_horizon_and_pipe_model_canopy_rig" ;
    qualia:stratumL2 "xpbd_terminal_foliar_spray_wind_and_perch_impulse" ;
    qualia:stratumL3 "terpenoids_lignin_cellulose" ;
    qualia:stratumL4 "cambium_xylem_phloem_and_mycorrhizal_hartig_net" ;
    qualia:stratumL5 "{spec['fire']}" ;
    qualia:stratumL6QuantumPhysics "prospect_psii_exciton_coherence_par_nir_canopy_transfer" .
"""
    (repo / "ontology" / "index.n3").write_text(index_n3, encoding="utf-8")

    perch_triples = "\n".join(f"<https://ecopunk.org/entity/taxa/{b}> ecopunk:canPerchOnTaxon <{iri}> ." for b in spec["perch_birds"])
    browse_triples = "\n".join(f"<https://ecopunk.org/entity/taxa/{b}> ecopunk:canGrazeTaxon <{iri}> ." for b in spec["browsers"])

    taxon_n3 = f"""@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{iri}>
    a ecopunk:TaxonEmbodiment , dwc:Taxon ;
    dwc:scientificName {json.dumps(sci_full)} ;
    dwc:vernacularName {json.dumps(spec['common'])} ;
    dwc:family {json.dumps(family)} ;
    dwc:order {json.dumps(order_name)} ;
    dwc:taxonConceptID <{apc_url}> ;
    ecopunk:gbifUsageKey "{gbif_key}"^^xsd:integer ;
    ecopunk:alaOccurrenceCount "{ala_occ}"^^xsd:integer ;
    ecopunk:domesticationStatus "{spec['dom']}" ;
{graft_n3}    ecopunk:fireResponse "{spec['fire']}" ;
    ecopunk:maxHeightM "{H}"^^xsd:double ;
    ecopunk:canopyWidthM "{W}"^^xsd:double ;
    ecopunk:rootDepthM "{R}"^^xsd:double ;
    ecopunk:leafMassPerAreaGm2 "{spec['lma']}"^^xsd:double ;
    ecopunk:leafDryMatterContentMgG "{spec['ldmc']}"^^xsd:double ;
    ecopunk:leafNitrogenMgG "{spec['leaf_n']}"^^xsd:double ;
    ecopunk:seedDryMassMg "{spec['seed_mg']}"^^xsd:double ;
    prov:wasDerivedFrom <https://doi.org/10.1038/s41597-021-01006-6> , <{apc_url}> .

{perch_triples}
{browse_triples}

{{
    ?bird ecopunk:canPerchOnTaxon <{iri}> ;
          ecopunk:landsOnBough ?tree .
    ?tree ecopunk:taxon <{iri}> .
}} => {{
    ?tree ecopunk:activatesMorph <{iri}#morph_bough_perch_deflection> ;
          ecopunk:emitsTopic <https://ecopunk.org/topic/bough_perch_impulse> .
}} .

{{
    ?tree ecopunk:taxon <{iri}> ;
          ecopunk:plantedOnSlopedTerrain ?cell .
}} => {{
    ?tree ecopunk:enforcesSubterraneanRootBoundaryIK <{iri}#joint_taproot_tip> .
}} .
"""
    (repo / "ontology" / "taxon.n3").write_text(taxon_n3, encoding="utf-8")

    for src_name, out_name in [("index.n3", "index.q42"), ("taxon.n3", "taxon.q42")]:
        rc = subprocess.run([
            SYNTH_EXE, "compile", "--source", str(repo / "ontology" / src_name),
            "--out", str(stage / out_name), "--format", "n3", "--context-iri", iri
        ], capture_output=True, text=True)
        if rc.returncode != 0:
            raise RuntimeError(f"{slug} compile {src_name} failed: {rc.stderr}")

    dist = repo / "dist"
    if dist.exists():
        shutil.rmtree(dist)

    res = subprocess.run([
        SYNTH_EXE, "produce", "--quality-profile", "authoring",
        "--source", str(repo / "source" / f"{slug}.vibe"),
        "--input", "index_q42", "q42", str(stage / "index.q42"),
        "--input", "taxon_q42", "q42", str(stage / "taxon.q42"),
        "--out", str(stage / f"{slug}.hmc"),
        "--export-dir", str(dist),
    ], capture_output=True, text=True)
    if res.returncode != 0:
        raise RuntimeError(f"produce failed for {slug}:\n{res.stdout}\n{res.stderr}")

    shutil.copy2(stage / f"{slug}.hmc", dist / f"{slug}.hmc")
    shutil.copy2(stage / "index.q42", dist / "index.q42")
    shutil.copy2(stage / "taxon.q42", dist / "taxon.q42")
    for fn in ["turnaround.png", "blueprint.svg", "spectral-slice.png", "foliage-albedo.png", "foliage-normal.png", "foliage-orm.png"]:
        if (dist / fn).exists():
            shutil.copy2(dist / fn, repo / "previews" / fn)
    shutil.rmtree(stage)

    vfy = subprocess.run([SYNTH_EXE, "verify-outputs", str(dist)], capture_output=True, text=True)
    if vfy.returncode != 0:
        raise RuntimeError(f"verify-outputs failed for {slug}: {vfy.stdout}\n{vfy.stderr}")

    p10d = parse_10d_binary(dist / f"{slug}-pbr.10d")
    phmc = parse_hmc_binary(dist / f"{slug}.hmc")
    print(f"[OK] {slug:<26} dom={spec['dom']:<31} H={H:>4.1f}m 10d={p10d['bytes']//1024:>4}KiB UV01={p10d['has_uv01']} MAT4={p10d['has_materials']} SKL={p10d['skl_magic']} EONT={p10d['eont_affordance_count']} HMC={phmc['mib']:.2f}MiB")


def main():
    wanted = set(sys.argv[1:])
    for slug, spec in WOODY_SPECS.items():
        if wanted and slug not in wanted:
            continue
        seal_woody_species(slug, spec)


if __name__ == "__main__":
    main()
