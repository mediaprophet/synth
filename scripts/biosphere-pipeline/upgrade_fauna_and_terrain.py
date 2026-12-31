#!/usr/bin/env python3
"""Wave 4 Fauna (6 Re-authored + 6 ECO-WP Upgraded) & Cotter Landscape/River Twins Upgrader (14 Assets).

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
- Strips baked substrate pads / tree branches from existing ECO-WP-* fauna while preserving
  their 3-layer zoological anatomy, osteology, myology, and synthesized .qac vocalizations.
- Re-authors gallus-gallus-domesticus, ovis-aries, eisenia-fetida, corvus-coronoides,
  varanus-varius, and iridomyrmex-purpureus as contiguous grounded 1:1 SI zoological twins.
- Upgrades cotter-bend-terrain and cotter-bend-river with full GTOP spatial boundary semantics,
  subterranean bedrock/water-table .m64 horizons, RCC8 landscape rules, UV01+MAT4 PBR, and QBDL v1 .hmc.
"""
from __future__ import annotations

import hashlib
import json
import math
import pathlib
import random
import re
import shutil
import struct
import subprocess
import sys

PIPE = pathlib.Path(__file__).resolve().parents[1]
ECO = PIPE.parent
sys.path.insert(0, r"C:\github\poiesis\website\tools")
from audit_all_assets import parse_10d_binary, parse_hmc_binary

SYNTH_EXE = r"C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\synth.exe"


FAUNA_SPECS = {
    # ── 6 Re-Authored Clean Contiguous Zoological Twins ──
    "gallus-gallus-domesticus": {
        "query_name": "Gallus gallus", "sci_override": "Gallus gallus domesticus",
        "common": "Domestic Chicken (Heritage Dual-Purpose)", "mode": "reauthor", "arch": "chicken",
        "dom": "domesticated_livestock", "progenitor": "Gallus gallus (Red Junglefowl)",
        "site": [-35.30, 149.12, 580.0], "height_m": 0.42, "length_m": 0.44, "width_m": 0.24, "mass_kg": 2.65,
        "temp_c": 41.2, "bmr_w": 8.4, "call_hz": [620.0, 1180.0], "tint": [0.68, 0.34, 0.16], "rough": 0.62,
        "sex_morphs": ["FemaleHen", "MaleRooster", "SubadultPullet", "SubadultCockerel"],
        "grazes": ["lolium-perenne", "trifolium-repens", "microlaena-stipoides", "brassica-oleracea", "camelina-sativa"],
        "perches": ["citrus-sinensis", "malus-domestica"],
        "housing_ref": "https://qualia.poiesis.org/entities/poultry-house-and-run",
    },
    "ovis-aries": {
        "query_name": "Ovis aries", "common": "Domestic Sheep (Pasture Merino-Cross)", "mode": "reauthor", "arch": "sheep",
        "dom": "domesticated_livestock", "progenitor": "Ovis gmelini (Asiatic Mouflon)",
        "site": [-35.31, 149.11, 582.0], "height_m": 0.86, "length_m": 1.28, "width_m": 0.48, "mass_kg": 68.0,
        "temp_c": 39.1, "bmr_w": 74.0, "call_hz": [285.0, 740.0], "tint": [0.88, 0.85, 0.78], "rough": 0.90,
        "sex_morphs": ["FemaleEwe", "MaleRam", "CastratedWether"],
        "grazes": ["rytidosperma-caespitosum", "microlaena-stipoides", "lolium-perenne", "trifolium-repens", "plantago-lanceolata", "atriplex-nummularia"],
        "perches": [],
        "housing_ref": "https://qualia.poiesis.org/entities/small-livestock-shelter",
    },
    "eisenia-fetida": {
        "query_name": "Eisenia fetida", "common": "Red Wiggler Compost Worm", "mode": "reauthor", "arch": "worm",
        "dom": "managed_vermiculture", "progenitor": "Eisenia fetida (Palaearctic forest-litter lumbricid)",
        "site": [-35.30, 149.12, 580.0], "height_m": 0.007, "length_m": 0.088, "width_m": 0.014, "mass_kg": 0.0009,
        "temp_c": 21.0, "bmr_w": 0.002, "call_hz": [45.0, 92.0], "tint": [0.58, 0.18, 0.16], "rough": 0.24,
        "sex_morphs": ["SimultaneousHermaphrodite"],
        "grazes": [], "perches": [],
        "housing_ref": "https://qualia.poiesis.org/entities/worm-farm",
    },
    "corvus-coronoides": {
        "query_name": "Corvus coronoides", "common": "Australian Raven", "mode": "reauthor", "arch": "raven",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.32, 149.08, 590.0], "height_m": 0.46, "length_m": 0.52, "width_m": 0.26, "mass_kg": 0.65,
        "temp_c": 40.6, "bmr_w": 3.8, "call_hz": [840.0, 1420.0], "tint": [0.09, 0.10, 0.14], "rough": 0.34,
        "sex_morphs": ["AdultMale", "AdultFemale"],
        "grazes": [],
        "perches": ["corymbia-aparrerinja", "eucalyptus-camaldulensis", "eucalyptus-melliodora", "eucalyptus-regnans", "banksia-integrifolia", "malus-domestica"],
        "housing_ref": None,
    },
    "varanus-varius": {
        "query_name": "Varanus varius", "common": "Lace Monitor (Goanna)", "mode": "reauthor", "arch": "goanna",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.33, 148.96, 545.0], "height_m": 0.28, "length_m": 1.65, "width_m": 0.44, "mass_kg": 6.8,
        "temp_c": 34.5, "bmr_w": 4.2, "call_hz": [160.0, 420.0], "tint": [0.22, 0.23, 0.20], "rough": 0.46,
        "sex_morphs": ["AdultMale", "AdultFemale"],
        "grazes": [],
        "perches": ["eucalyptus-camaldulensis", "corymbia-aparrerinja"],
        "housing_ref": None,
    },
    "iridomyrmex-purpureus": {
        "query_name": "Iridomyrmex purpureus", "common": "Australian Meat Ant", "mode": "reauthor", "arch": "meat_ant",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.30, 149.09, 585.0], "height_m": 0.005, "length_m": 0.009, "width_m": 0.007, "mass_kg": 0.000015,
        "temp_c": 28.0, "bmr_w": 0.0001, "call_hz": [210.0, 520.0], "tint": [0.58, 0.20, 0.14], "rough": 0.32,
        "sex_morphs": ["SterileWorkerFemale", "AlateQueen", "AlateMale"],
        "grazes": [], "perches": [], "housing_ref": None,
    },
    # ── 6 Existing ECO-WP-* Native Fauna (strip baked pads/perches, preserve 3-layer anatomy + .qac) ──
    "macropus-giganteus": {
        "query_name": "Macropus giganteus", "common": "Eastern Grey Kangaroo", "mode": "ecowp",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.32, 148.96, 550.0], "height_m": 1.62, "length_m": 1.72, "width_m": 0.56, "mass_kg": 54.0,
        "temp_c": 36.2, "bmr_w": 49.7, "tint": [0.50, 0.49, 0.47], "rough": 0.84,
        "qac_var": "kangaroo_qac", "qac_key": "macropus-giganteus-call.qac",
        "sex_morphs": ["AdultMaleBoomer", "AdultFemaleFlyer"],
        "grazes": ["themeda-triandra", "microlaena-stipoides", "rytidosperma-caespitosum", "poa-labillardierei", "austrostipa-scabra"],
        "perches": [], "housing_ref": None,
    },
    "wallabia-bicolor": {
        "query_name": "Wallabia bicolor", "common": "Swamp Wallaby", "mode": "ecowp",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.34, 148.95, 545.0], "height_m": 0.82, "length_m": 1.32, "width_m": 0.42, "mass_kg": 17.0,
        "temp_c": 36.4, "bmr_w": 22.5, "tint": [0.30, 0.24, 0.20], "rough": 0.84,
        "qac_var": "wallaby_qac", "qac_key": "wallabia-bicolor-call.qac",
        "sex_morphs": ["AdultMale", "AdultFemale"],
        "grazes": ["poa-labillardierei", "lomandra-longifolia", "dicksonia-antarctica", "bursaria-spinosa", "callistemon-sieberi"],
        "perches": [], "housing_ref": None,
    },
    "phascolarctos-cinereus": {
        "query_name": "Phascolarctos cinereus", "common": "Koala", "mode": "ecowp",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.33, 148.96, 555.0], "height_m": 0.72, "length_m": 0.48, "width_m": 0.42, "mass_kg": 9.8,
        "temp_c": 36.1, "bmr_w": 12.8, "tint": [0.46, 0.43, 0.40], "rough": 0.86,
        "qac_var": "koala_qac", "qac_key": "phascolarctos-cinereus-call.qac",
        "sex_morphs": ["AdultMale", "AdultFemale"],
        "grazes": ["eucalyptus-camaldulensis", "eucalyptus-melliodora", "eucalyptus-dalrympleana", "eucalyptus-regnans", "corymbia-aparrerinja"],
        "perches": ["eucalyptus-camaldulensis", "eucalyptus-melliodora", "eucalyptus-dalrympleana", "corymbia-aparrerinja"],
        "housing_ref": None,
    },
    "vombatus-ursinus": {
        "query_name": "Vombatus ursinus", "common": "Bare-Nosed Wombat", "mode": "ecowp",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.34, 148.95, 542.0], "height_m": 0.42, "length_m": 0.98, "width_m": 0.44, "mass_kg": 28.0,
        "temp_c": 35.5, "bmr_w": 24.0, "tint": [0.40, 0.35, 0.29], "rough": 0.86,
        "qac_var": "wombat_qac", "qac_key": "vombatus-ursinus-call.qac",
        "sex_morphs": ["AdultMale", "AdultFemale"],
        "grazes": ["poa-labillardierei", "microlaena-stipoides", "themeda-triandra", "lomandra-longifolia"],
        "perches": [], "housing_ref": None,
    },
    "ornithorhynchus-anatinus": {
        "query_name": "Ornithorhynchus anatinus", "common": "Platypus", "mode": "ecowp",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.33, 148.94, 532.0], "height_m": 0.15, "length_m": 0.52, "width_m": 0.22, "mass_kg": 1.7,
        "temp_c": 32.0, "bmr_w": 3.4, "tint": [0.32, 0.23, 0.16], "rough": 0.56,
        "qac_var": "platypus_qac", "qac_key": "ornithorhynchus-anatinus-call.qac",
        "sex_morphs": ["AdultMaleSpurred", "AdultFemale"],
        "grazes": [], "perches": [], "housing_ref": None,
    },
    "dacelo-novaeguineae": {
        "query_name": "Dacelo novaeguineae", "common": "Laughing Kookaburra", "mode": "ecowp",
        "dom": "wild_indigenous", "progenitor": None,
        "site": [-35.32, 148.96, 555.0], "height_m": 0.42, "length_m": 0.43, "width_m": 0.24, "mass_kg": 0.34,
        "temp_c": 39.2, "bmr_w": 1.8, "tint": [0.58, 0.48, 0.38], "rough": 0.48,
        "qac_var": "kookaburra_qac", "qac_key": "dacelo-novaeguineae-call.qac",
        "sex_morphs": ["AdultMaleBlueRump", "AdultFemaleRufousRump"],
        "grazes": [],
        "perches": ["corymbia-aparrerinja", "eucalyptus-camaldulensis", "eucalyptus-melliodora", "banksia-integrifolia", "malus-domestica"],
        "housing_ref": None,
    },
}


# ── Geometry Helpers for Contiguous Grounded Re-Authored Fauna ──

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
    lat = (1.0, 0.0, 0.0) if abs(t[0]) < 0.88 else (0.0, 0.0, 1.0)
    n = norm(cross(lat, t))
    b = norm(cross(t, n))
    return t, n, b

def ellipse_ring(center, n, b, rx, ry, k=14):
    out = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        p = add(center, add(mul(n, rx * math.cos(ang)), mul(b, ry * math.sin(ang))))
        out.append([round(p[0], 5), round(p[1], 5), round(p[2], 5)])
    return out

def loft_spine(spine_rxy, k=14):
    """spine_rxy: list of ((x,y,z), rx, ry) where rx is vertical/normal and ry is lateral/binormal."""
    m = len(spine_rxy)
    pts = [s[0] for s in spine_rxy]
    secs = []
    for i, (p, rx, ry) in enumerate(spine_rxy):
        t = sub(pts[1], pts[0]) if i == 0 else (sub(pts[-1], pts[-2]) if i == m - 1 else sub(pts[i + 1], pts[i - 1]))
        _, n, b = frame_tangent(t)
        secs.append(ellipse_ring(p, n, b, max(0.0002, rx), max(0.0002, ry), k))
    return secs

def fmt(obj) -> str:
    if isinstance(obj, bool): return "true" if obj else "false"
    if isinstance(obj, int): return str(obj)
    if isinstance(obj, float): return f"{obj:.5f}"
    if isinstance(obj, str): return json.dumps(obj)
    if isinstance(obj, (list, tuple)): return "[" + ",".join(fmt(x) for x in obj) + "]"
    raise TypeError(type(obj))


class FaunaBuilder:
    def __init__(self, slug: str, title: str):
        self.slug = slug
        self.title = title
        self.lines = [f"// {title} ({slug}) — Contiguous Grounded 1:1 SI Zoological Embodiment", 'requires [capability("capability.invoke")];', ""]
        self.parts = []
        self.seq = 0

    def loft(self, prefix: str, secs, interp="cubic"):
        self.seq += 1
        var = f"m_{prefix}_{self.seq}"
        self.lines.append(f'let {var} = capability.invoke("hypermedia.manifold.loft", {{sections:{fmt(secs)},interpolation:"{interp}",samples:2,caps:true}});')
        return var

    def part(self, key: str, var: str, uberon: str, rgb, rough=0.65, parent=None):
        self.parts.append((key, var, uberon, rgb, rough, parent))


def build_reauthored_fauna(slug: str, spec: dict) -> tuple[str, str, str]:
    """Returns (prefix_vibe, qac_var, qac_key)."""
    fb = FaunaBuilder(slug, f"{spec.get('sci_override') or spec['query_name']} ({spec['common']})")
    arch = spec["arch"]

    if arch == "chicken":
        # Grounded at y=0.000; +Z anterior, +Y up
        torso = [
            ((0.0, 0.21, -0.12), 0.048, 0.044),
            ((0.0, 0.20, -0.05), 0.082, 0.074),
            ((0.0, 0.19, 0.02),  0.092, 0.082),
            ((0.0, 0.21, 0.09),  0.082, 0.072),
            ((0.0, 0.25, 0.13),  0.054, 0.048),
        ]
        fb.part("axial_plumed_torso", fb.loft("torso", loft_spine(torso, 16)), "UBERON:0002100", [0.68, 0.33, 0.15], 0.68)
        neck_head = [
            ((0.0, 0.24, 0.11), 0.048, 0.044),
            ((0.0, 0.30, 0.14), 0.036, 0.033),
            ((0.0, 0.35, 0.15), 0.028, 0.026),
            ((0.0, 0.375, 0.165), 0.027, 0.024),
            ((0.0, 0.372, 0.190), 0.018, 0.016),
        ]
        fb.part("cervical_hackle_and_cranium", fb.loft("neck_head", loft_spine(neck_head, 14)), "UBERON:0000974", [0.76, 0.42, 0.16], 0.62, "axial_plumed_torso")
        beak = [
            ((0.0, 0.368, 0.184), 0.011, 0.010),
            ((0.0, 0.364, 0.204), 0.006, 0.006),
            ((0.0, 0.359, 0.220), 0.0015, 0.0015),
        ]
        fb.part("keratinous_beak", fb.loft("beak", loft_spine(beak, 10), "linear"), "UBERON:0001869", [0.88, 0.72, 0.22], 0.38, "cervical_hackle_and_cranium")
        # Serrated crimson single comb
        comb = [
            ((0.0, 0.392, 0.148), 0.010, 0.003),
            ((0.0, 0.408, 0.160), 0.018, 0.0035),
            ((0.0, 0.415, 0.174), 0.020, 0.0035),
            ((0.0, 0.402, 0.188), 0.012, 0.003),
        ]
        fb.part("crimson_single_comb", fb.loft("comb", loft_spine(comb, 10)), "UBERON:0008291", [0.84, 0.10, 0.12], 0.46, "cervical_hackle_and_cranium")
        for sgn, side in [(-1, "left"), (1, "right")]:
            wat = [((sgn * 0.009, 0.356, 0.182), 0.006, 0.0025), ((sgn * 0.011, 0.336, 0.184), 0.011, 0.003), ((sgn * 0.009, 0.324, 0.182), 0.005, 0.002)]
            fb.part(f"wattle_{side}", fb.loft(f"wat_{side}", loft_spine(wat, 8)), "UBERON:0008292", [0.84, 0.10, 0.12], 0.46, "cervical_hackle_and_cranium")
            eye = [((sgn * 0.022, 0.376, 0.172), 0.004, 0.003), ((sgn * 0.025, 0.376, 0.176), 0.0045, 0.0035), ((sgn * 0.022, 0.376, 0.180), 0.003, 0.002)]
            fb.part(f"eye_{side}", fb.loft(f"eye_{side}", loft_spine(eye, 8)), "UBERON:0000970", [0.18, 0.10, 0.04], 0.18, "cervical_hackle_and_cranium")
            wing = [
                ((sgn * 0.068, 0.225, 0.075), 0.036, 0.016),
                ((sgn * 0.086, 0.205, 0.010), 0.052, 0.018),
                ((sgn * 0.078, 0.188, -0.065), 0.042, 0.014),
                ((sgn * 0.056, 0.180, -0.125), 0.018, 0.007),
            ]
            fb.part(f"folded_wing_{side}", fb.loft(f"wing_{side}", loft_spine(wing, 10)), "UBERON:0000023", [0.58, 0.26, 0.12], 0.64, "axial_plumed_torso")
            # Thigh + feathered tibiotarsus + yellow scaled shank + 4-toed grounded foot (y=0.000)
            leg = [
                ((sgn * 0.042, 0.165, 0.005), 0.032, 0.028),
                ((sgn * 0.045, 0.105, -0.012), 0.018, 0.016),
                ((sgn * 0.045, 0.052, 0.002), 0.0075, 0.0075),
                ((sgn * 0.045, 0.008, 0.008), 0.007, 0.007),
            ]
            fb.part(f"shank_leg_{side}", fb.loft(f"leg_{side}", loft_spine(leg, 10)), "UBERON:0000978", [0.86, 0.68, 0.20], 0.52, "axial_plumed_torso")
            for ti, (taz, tlen) in enumerate([(-0.42, 0.042), (0.0, 0.050), (0.42, 0.042), (3.14, 0.026)]):
                tx0, tz0 = sgn * 0.045, 0.008
                toe = [((tx0, 0.005, tz0), 0.0045, 0.0045), ((tx0 + math.sin(taz)*tlen*0.6, 0.0035, tz0 + math.cos(taz)*tlen*0.6), 0.0035, 0.0035), ((tx0 + math.sin(taz)*tlen, 0.002, tz0 + math.cos(taz)*tlen), 0.0015, 0.0015)]
                fb.part(f"toe_{side}_{ti}", fb.loft(f"toe_{side}_{ti}", loft_spine(toe, 7), "linear"), "UBERON:0001466", [0.84, 0.66, 0.18], 0.54, f"shank_leg_{side}")
        # Arched tail rectrices & sickles
        for ri in range(5):
            off = (ri - 2) * 0.014
            tail = [
                ((off * 0.5, 0.22, -0.11), 0.024, 0.008),
                ((off * 0.9, 0.29 + 0.01 * (2 - abs(ri - 2)), -0.18), 0.032, 0.006),
                ((off * 1.2, 0.31 - 0.02 * abs(ri - 2), -0.25), 0.022, 0.004),
                ((off * 1.3, 0.24, -0.29), 0.008, 0.002),
            ]
            fb.part(f"tail_rectrix_{ri}", fb.loft(f"tail_{ri}", loft_spine(tail, 8)), "UBERON:0011776", [0.14, 0.20, 0.18], 0.42, "axial_plumed_torso")

    elif arch == "sheep":
        # Grounded cloven hooves at y=0.000; woolly barrel torso + neck + ovine head + ears + 4 legs + tail
        torso = [
            ((0.0, 0.58, -0.44), 0.14, 0.13),
            ((0.0, 0.60, -0.26), 0.22, 0.21),
            ((0.0, 0.59, -0.02), 0.24, 0.23),
            ((0.0, 0.60, 0.22),  0.22, 0.20),
            ((0.0, 0.62, 0.38),  0.15, 0.14),
        ]
        fb.part("woolly_fleece_torso", fb.loft("torso", loft_spine(torso, 18)), "UBERON:0002100", [0.90, 0.87, 0.80], 0.92)
        neck = [
            ((0.0, 0.60, 0.30), 0.145, 0.130),
            ((0.0, 0.69, 0.42), 0.115, 0.100),
            ((0.0, 0.77, 0.52), 0.082, 0.074),
        ]
        fb.part("woolly_cervical_neck", fb.loft("neck", loft_spine(neck, 14)), "UBERON:0000974", [0.88, 0.85, 0.78], 0.90, "woolly_fleece_torso")
        head = [
            ((0.0, 0.77, 0.50), 0.076, 0.068),
            ((0.0, 0.775, 0.56), 0.064, 0.056),
            ((0.0, 0.74, 0.63), 0.044, 0.038),
            ((0.0, 0.71, 0.69), 0.028, 0.026),
        ]
        fb.part("ovine_cranium_muzzle", fb.loft("head", loft_spine(head, 14)), "UBERON:0000033", [0.82, 0.79, 0.73], 0.76, "woolly_cervical_neck")
        tail = [((0.0, 0.58, -0.42), 0.052, 0.048), ((0.0, 0.49, -0.49), 0.042, 0.038), ((0.0, 0.40, -0.51), 0.024, 0.022)]
        fb.part("woolly_tail", fb.loft("tail", loft_spine(tail, 10)), "UBERON:0002415", [0.88, 0.85, 0.78], 0.90, "woolly_fleece_torso")
        for sgn, side in [(-1, "left"), (1, "right")]:
            ear = [((sgn * 0.055, 0.80, 0.53), 0.018, 0.012), ((sgn * 0.105, 0.79, 0.52), 0.024, 0.008), ((sgn * 0.145, 0.775, 0.51), 0.012, 0.005)]
            fb.part(f"pinna_ear_{side}", fb.loft(f"ear_{side}", loft_spine(ear, 10)), "UBERON:0001757", [0.80, 0.75, 0.70], 0.74, "ovine_cranium_muzzle")
            eye = [((sgn * 0.054, 0.785, 0.565), 0.009, 0.007), ((sgn * 0.060, 0.785, 0.573), 0.010, 0.008), ((sgn * 0.054, 0.785, 0.581), 0.008, 0.006)]
            fb.part(f"eye_{side}", fb.loft(f"eye_{side}", loft_spine(eye, 8)), "UBERON:0000970", [0.22, 0.16, 0.08], 0.22, "ovine_cranium_muzzle")
            for z_leg, l_tag in [(0.26, "fore"), (-0.30, "hind")]:
                leg = [
                    ((sgn * 0.125, 0.46, z_leg), 0.065, 0.058),
                    ((sgn * 0.120, 0.28, z_leg - 0.015), 0.034, 0.032),
                    ((sgn * 0.118, 0.12, z_leg), 0.022, 0.021),
                    ((sgn * 0.118, 0.028, z_leg + 0.008), 0.020, 0.019),
                ]
                fb.part(f"{l_tag}_limb_{side}", fb.loft(f"{l_tag}_{side}", loft_spine(leg, 10)), "UBERON:0002101", [0.34, 0.31, 0.28], 0.72, "woolly_fleece_torso")
                hoof = [((sgn * 0.118, 0.032, z_leg + 0.008), 0.022, 0.021), ((sgn * 0.118, 0.001, z_leg + 0.020), 0.025, 0.023)]
                fb.part(f"{l_tag}_cloven_hoof_{side}", fb.loft(f"hoof_{l_tag}_{side}", loft_spine(hoof, 10), "linear"), "UBERON:0002061", [0.16, 0.15, 0.14], 0.44, f"{l_tag}_limb_{side}")

    elif arch == "worm":
        # 1:1 SI 88mm Red Wiggler worm resting in a gentle grounded S-wave at y = 0.000..0.007m
        n_pts = 26
        body = []
        clit = []
        for i in range(n_pts):
            u = i / (n_pts - 1)
            z = -0.044 + 0.088 * u
            x = 0.0055 * math.sin(2.2 * math.pi * u)
            r_base = 0.0028 * math.sin(math.pi * min(1.0, (u + 0.04) * 0.96)) ** 0.45 + 0.0005
            # Metameric annulation ripple
            ann = 1.0 + 0.08 * math.cos(36.0 * math.pi * u)
            rx = r_base * 0.88 * ann
            ry = r_base * 1.04 * ann
            body.append(((x, rx, z), rx, ry))
            if 0.62 <= u <= 0.76:
                clit.append(((x, rx, z), rx * 1.24, ry * 1.24))
        fb.part("metameric_hydrostatic_body", fb.loft("worm_body", loft_spine(body, 16)), "UBERON:0002100", [0.58, 0.16, 0.15], 0.22)
        fb.part("glandular_clitellum_saddle", fb.loft("clitellum", loft_spine(clit, 16)), "UBERON:0000992", [0.76, 0.44, 0.34], 0.26, "metameric_hydrostatic_body")

    elif arch == "raven":
        # Contiguous Australian Raven grounded at y=0.000 (NO detached head, NO wooden perch!)
        torso = [
            ((0.0, 0.19, -0.12), 0.036, 0.034),
            ((0.0, 0.22, -0.04), 0.062, 0.056),
            ((0.0, 0.25, 0.04),  0.068, 0.060),
            ((0.0, 0.29, 0.10),  0.052, 0.048),
        ]
        fb.part("glossy_corvid_torso", fb.loft("torso", loft_spine(torso, 16)), "UBERON:0002100", [0.07, 0.08, 0.12], 0.30)
        # Continuous neck + puffed throat hackles + cranium!
        neck_head = [
            ((0.0, 0.28, 0.08),  0.050, 0.046),
            ((0.0, 0.34, 0.115), 0.044, 0.040),
            ((0.0, 0.39, 0.135), 0.038, 0.035),
            ((0.0, 0.415, 0.155), 0.036, 0.033),
            ((0.0, 0.410, 0.185), 0.025, 0.023),
        ]
        fb.part("hackle_neck_and_cranium", fb.loft("neck_head", loft_spine(neck_head, 16)), "UBERON:0000974", [0.08, 0.09, 0.14], 0.28, "glossy_corvid_torso")
        hackles = [
            ((0.0, 0.36, 0.148), 0.024, 0.026),
            ((0.0, 0.32, 0.158), 0.030, 0.028),
            ((0.0, 0.28, 0.142), 0.018, 0.018),
        ]
        fb.part("lanceolate_throat_hackles", fb.loft("hackles", loft_spine(hackles, 12)), "UBERON:0000022", [0.06, 0.07, 0.11], 0.32, "hackle_neck_and_cranium")
        bill = [
            ((0.0, 0.405, 0.180), 0.019, 0.016),
            ((0.0, 0.398, 0.215), 0.013, 0.011),
            ((0.0, 0.388, 0.246), 0.003, 0.0025),
        ]
        fb.part("heavy_corvid_bill", fb.loft("bill", loft_spine(bill, 12)), "UBERON:0001869", [0.05, 0.05, 0.06], 0.26, "hackle_neck_and_cranium")
        tail = [
            ((0.0, 0.19, -0.11), 0.016, 0.034),
            ((0.0, 0.15, -0.21), 0.010, 0.048),
            ((0.0, 0.11, -0.31), 0.005, 0.056),
        ]
        fb.part("graduated_fan_tail", fb.loft("tail", loft_spine(tail, 12)), "UBERON:0011776", [0.06, 0.07, 0.10], 0.32, "glossy_corvid_torso")
        for sgn, side in [(-1, "left"), (1, "right")]:
            eye = [((sgn * 0.028, 0.415, 0.168), 0.005, 0.004), ((sgn * 0.032, 0.415, 0.173), 0.0055, 0.0045), ((sgn * 0.028, 0.415, 0.178), 0.004, 0.003)]
            fb.part(f"white_iris_eye_{side}", fb.loft(f"eye_{side}", loft_spine(eye, 8)), "UBERON:0000970", [0.90, 0.92, 0.94], 0.15, "hackle_neck_and_cranium")
            wing = [
                ((sgn * 0.055, 0.265, 0.065), 0.038, 0.016),
                ((sgn * 0.068, 0.225, -0.025), 0.048, 0.018),
                ((sgn * 0.052, 0.180, -0.135), 0.034, 0.012),
                ((sgn * 0.028, 0.145, -0.235), 0.012, 0.005),
            ]
            fb.part(f"folded_primary_wing_{side}", fb.loft(f"wing_{side}", loft_spine(wing, 12)), "UBERON:0000023", [0.07, 0.08, 0.13], 0.28, "glossy_corvid_torso")
            leg = [
                ((sgn * 0.036, 0.185, 0.005), 0.024, 0.022),
                ((sgn * 0.038, 0.110, -0.012), 0.011, 0.010),
                ((sgn * 0.038, 0.045, 0.004), 0.006, 0.006),
                ((sgn * 0.038, 0.007, 0.010), 0.006, 0.006),
            ]
            fb.part(f"tarsometatarsus_{side}", fb.loft(f"leg_{side}", loft_spine(leg, 10)), "UBERON:0000978", [0.08, 0.08, 0.09], 0.44, "glossy_corvid_torso")
            for ti, (taz, tlen) in enumerate([(-0.38, 0.040), (0.0, 0.048), (0.38, 0.040), (3.14, 0.032)]):
                tx0, tz0 = sgn * 0.038, 0.010
                toe = [((tx0, 0.004, tz0), 0.004, 0.004), ((tx0 + math.sin(taz)*tlen, 0.0018, tz0 + math.cos(taz)*tlen), 0.0015, 0.0015)]
                fb.part(f"digit_{side}_{ti}", fb.loft(f"dig_{side}_{ti}", loft_spine(toe, 7), "linear"), "UBERON:0001466", [0.07, 0.07, 0.08], 0.42, f"tarsometatarsus_{side}")

    elif arch == "goanna":
        # 1.65m Lace Monitor grounded sprawling limbs & long laterally-compressed tail
        spine = [
            ((0.0, 0.012, -0.98), 0.008, 0.005),
            ((0.02, 0.024, -0.72), 0.022, 0.014),
            ((-0.02, 0.048, -0.44), 0.042, 0.030),
            ((0.0, 0.095, -0.18), 0.068, 0.064),
            ((0.0, 0.115, 0.06),  0.078, 0.084),
            ((0.0, 0.125, 0.28),  0.068, 0.070),
            ((0.0, 0.165, 0.44),  0.048, 0.046),
            ((0.0, 0.195, 0.56),  0.042, 0.044),
            ((0.0, 0.185, 0.67),  0.024, 0.026),
        ]
        fb.part("banded_squamate_body_and_tail", fb.loft("spine", loft_spine(spine, 16)), "UBERON:0002100", [0.20, 0.21, 0.18], 0.46)
        # Cream dorsal cross-bands
        for bi, bz in enumerate([-0.12, 0.04, 0.20]):
            band = [((0.0, 0.115, bz - 0.025), 0.079, 0.085), ((0.0, 0.116, bz + 0.025), 0.079, 0.085)]
            fb.part(f"cream_dorsal_band_{bi}", fb.loft(f"band_{bi}", loft_spine(band, 14), "linear"), "UBERON:0002097", [0.76, 0.72, 0.52], 0.48, "banded_squamate_body_and_tail")
        tongue = [((0.0, 0.178, 0.66), 0.003, 0.005), ((0.0, 0.172, 0.72), 0.0015, 0.008)]
        fb.part("forked_sensory_tongue", fb.loft("tongue", loft_spine(tongue, 8), "linear"), "UBERON:0001723", [0.28, 0.22, 0.48], 0.30, "banded_squamate_body_and_tail")
        for sgn, side in [(-1, "left"), (1, "right")]:
            for z_l, tag in [(0.26, "fore"), (-0.16, "hind")]:
                limb = [
                    ((sgn * 0.062, 0.105, z_l), 0.036, 0.034),
                    ((sgn * 0.165, 0.078, z_l + 0.03), 0.028, 0.026),
                    ((sgn * 0.185, 0.018, z_l + 0.07), 0.020, 0.022),
                    ((sgn * 0.205, 0.008, z_l + 0.12), 0.012, 0.026),
                ]
                fb.part(f"sprawling_{tag}_limb_{side}", fb.loft(f"{tag}_{side}", loft_spine(limb, 10)), "UBERON:0002101", [0.22, 0.22, 0.19], 0.48, "banded_squamate_body_and_tail")

    else:  # meat_ant (1:1 SI 9mm worker)
        gaster = [((0.0, 0.0024, -0.0042), 0.0005, 0.0005), ((0.0, 0.0028, -0.0028), 0.0014, 0.0013), ((0.0, 0.0026, -0.0012), 0.0007, 0.0007)]
        fb.part("iridescent_gaster", fb.loft("gaster", loft_spine(gaster, 14)), "UBERON:0000916", [0.14, 0.16, 0.30], 0.24)
        petiole = [((0.0, 0.0025, -0.0013), 0.00035, 0.00035), ((0.0, 0.0030, -0.0008), 0.00045, 0.00035), ((0.0, 0.0026, -0.0003), 0.00035, 0.00035)]
        fb.part("nodal_petiole", fb.loft("petiole", loft_spine(petiole, 10)), "UBERON:0002100", [0.54, 0.20, 0.14], 0.34, "iridescent_gaster")
        meso = [((0.0, 0.0026, -0.0004), 0.00055, 0.00050), ((0.0, 0.0030, 0.0008), 0.00085, 0.00072), ((0.0, 0.0032, 0.0020), 0.00090, 0.00080), ((0.0, 0.0029, 0.0028), 0.00050, 0.00048)]
        fb.part("rufous_mesosoma_alitrunk", fb.loft("mesosoma", loft_spine(meso, 14)), "UBERON:0000915", [0.64, 0.22, 0.14], 0.34, "nodal_petiole")
        head = [((0.0, 0.0030, 0.0027), 0.00055, 0.00055), ((0.0, 0.0032, 0.0036), 0.00095, 0.00098), ((0.0, 0.0028, 0.0045), 0.00055, 0.00062)]
        fb.part("prognathous_head_capsule", fb.loft("head", loft_spine(head, 14)), "UBERON:0000033", [0.68, 0.24, 0.15], 0.32, "rufous_mesosoma_alitrunk")
        for sgn, side in [(-1, "left"), (1, "right")]:
            mand = [((sgn * 0.00045, 0.0026, 0.0044), 0.00022, 0.00022), ((sgn * 0.00012, 0.0024, 0.0051), 0.00012, 0.00015)]
            fb.part(f"serrated_mandible_{side}", fb.loft(f"mand_{side}", loft_spine(mand, 8), "linear"), "UBERON:0001684", [0.32, 0.10, 0.08], 0.28, "prognathous_head_capsule")
            ant = [((sgn * 0.00035, 0.0034, 0.0042), 0.00012, 0.00012), ((sgn * 0.0014, 0.0044, 0.0052), 0.00011, 0.00011), ((sgn * 0.0019, 0.0036, 0.0064), 0.00009, 0.00009)]
            fb.part(f"geniculate_antenna_{side}", fb.loft(f"ant_{side}", loft_spine(ant, 8)), "UBERON:0000972", [0.46, 0.18, 0.12], 0.36, "prognathous_head_capsule")
            for li, lz in enumerate([0.0021, 0.0009, -0.0002]):
                leg = [
                    ((sgn * 0.00055, 0.0025, lz), 0.00020, 0.00020),
                    ((sgn * 0.0021, 0.0033, lz + (1 - li) * 0.0008), 0.00016, 0.00016),
                    ((sgn * 0.0028, 0.0012, lz + (1 - li) * 0.0014), 0.00012, 0.00012),
                    ((sgn * 0.0033, 0.00012, lz + (1 - li) * 0.0018), 0.00010, 0.00010),
                ]
                fb.part(f"leg_{side}_{li}", fb.loft(f"leg_{side}_{li}", loft_spine(leg, 8)), "UBERON:0002101", [0.44, 0.16, 0.12], 0.38, "rufous_mesosoma_alitrunk")

    pdefs = []
    for key, var, ub, rgb, rough, parent in fb.parts:
        par = f'parent:"{parent}",' if parent else ""
        rgba = [round(c, 3) for c in rgb] + [1.0]
        pdefs.append(f'{{key:"{key}",{par}mesh:{var},semantic_id:"{ub}#{key}",color:{fmt(rgba)},roughness:{round(rough,2)},metallic:0.0,shading:"smooth"}}')
    fb.lines.append(f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{fb.title}",parts:[{",".join(pdefs)}]}});\n')

    # Synthesize species-specific .qac acoustic bio-cue
    f1, f2 = spec["call_hz"]
    us = slug.replace("-", "_")
    qac_block = f"""
let call_t1 = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {f1}, sample_rate: 48000, frames: 24000, amplitude: 0.44 }});
let call_f1 = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: call_t1, mode: "bandpass", cutoff_hz: {round(f1*1.15,1)}, q: 1.4, gain_db: 1.0 }});
let call_t2 = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {f2}, sample_rate: 48000, frames: 24000, amplitude: 0.30 }});
let call_f2 = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: call_t2, mode: "bandpass", cutoff_hz: {round(f2*1.1,1)}, q: 1.6, gain_db: 0.5 }});
let call_mix = capability.invoke("hypermedia.acoustics.mix_tracks", {{
    tracks: [
        {{ audio: call_f1, gain: 0.88, offset_seconds: 0.0, fade_in_seconds: 0.03, fade_out_seconds: 0.16 }},
        {{ audio: call_f2, gain: 0.72, offset_seconds: 0.05, fade_in_seconds: 0.04, fade_out_seconds: 0.18 }}
    ],
    master_gain: 0.90
}});
let fauna_call_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{
    audio: call_mix, bitrate: 96000, format: "qac",
    species_id: "urn:qualia:taxon:{us}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"
}});
"""
    return "\n".join(fb.lines) + qac_block, "fauna_call_qac", f"{slug}-call.qac"


def build_ecowp_fauna_prefix(slug: str, spec: dict) -> tuple[str, str, str]:
    """Strip baked substrate pads & baked eucalypt perch branches from ECO-WP-* fauna,
    and preserve their synthesized .qac acoustic block!"""
    vibe_path = ECO / slug / "source" / f"{slug}.vibe"
    orig = vibe_path.read_text(encoding="utf-8")
    m_asm = re.search(r'let\s+assembly\s*=\s*capability\.invoke\("hypermedia\.manifold\.sweep_assembly_profile",\s*\{.*?\n\}\);', orig, re.S)
    if not m_asm:
        raise RuntimeError(f"Could not find sweep_assembly_profile in {vibe_path}")

    asm_text = m_asm.group(0)
    # Remove baked substrate pads & baked eucalypt tree branches from parts: [...]
    asm_clean = re.sub(
        r'^\s*\{\s*key:\s*"(?:ground_contact_pad|burrow_apron_pad|creek_bank_pad|eucalypt_[^"]*)"[^\n]*\},?\n',
        '',
        asm_text,
        flags=re.M,
    )
    prefix = orig[:m_asm.start()] + asm_clean + "\n"

    # Extract existing acoustic .qac synthesis block from the tail if present
    tail_orig = orig[m_asm.end():]
    m_qac = re.search(r'(let\s+raw_\w+\s*=\s*capability\.invoke\("hypermedia\.acoustics\.synthesize_tone".*?encode_aac",\s*\{.*?\}\);)', tail_orig, re.S)
    if m_qac:
        return prefix + "\n" + m_qac.group(1) + "\n", spec["qac_var"], spec["qac_key"]

    # Fallback if already upgraded previously: keep existing call_t1..encode_aac block
    m_qac2 = re.search(r'(let\s+\w+\s*=\s*capability\.invoke\("hypermedia\.acoustics\.synthesize_tone".*?encode_aac",\s*\{.*?\}\);)', tail_orig, re.S)
    if m_qac2:
        # Detect variable name of encode_aac
        m_var = re.search(r'let\s+(\w+)\s*=\s*capability\.invoke\("hypermedia\.acoustics\.encode_aac"', m_qac2.group(1))
        qvar = m_var.group(1) if m_var else spec["qac_var"]
        return prefix + "\n" + m_qac2.group(1) + "\n", qvar, spec["qac_key"]

    raise RuntimeError(f"Could not locate .qac synthesis block in {vibe_path}")


def seal_fauna_species(slug: str, spec: dict):
    us = slug.replace("-", "_")
    repo = ECO / slug
    iri = f"https://ecopunk.org/entity/taxa/{slug}"
    bio_path = PIPE / "sources" / f"{slug}.json"
    bio = json.loads(bio_path.read_text(encoding="utf-8")) if bio_path.exists() else {}
    sm = bio.get("summary", {})
    sci_full = spec.get("sci_override") or sm.get("gbif_scientific_name") or spec["query_name"]
    family = sm.get("family") or "Animalia"
    order_name = sm.get("order") or "Metazoa"
    afd_url = sm.get("apc_taxon_concept") or f"https://bie.ala.org.au/search?q={spec['query_name'].replace(' ', '+')}"
    gbif_key = sm.get("gbif_usage_key") or 0
    ala_occ = sm.get("ala_total_occurrences") or 0

    for sub_ in ("source", "ontology", ".synth", "dossier", "previews"):
        (repo / sub_).mkdir(parents=True, exist_ok=True)
    stage = repo / ".synth" / "stage"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True, exist_ok=True)

    prefix_vibe, qac_var, qac_key = build_reauthored_fauna(slug, spec) if spec["mode"] == "reauthor" else build_ecowp_fauna_prefix(slug, spec)

    H = spec["height_m"]
    L = spec["length_m"]
    W = spec["width_m"]
    M = spec["mass_kg"]
    tint = spec["tint"]
    rough = spec["rough"]
    seed = int(hashlib.sha256(slug.encode()).hexdigest()[:6], 16) % 99991
    lat, lon, elev = spec["site"]

    env_xy = round(max(W * 3.0, 0.05), 4)
    env_l = round(max(L * 3.0, 0.05), 4)
    env_h = round(max(H * 3.0, 0.05), 4)
    env_m_lo = round(max(0.000001, M * 0.15), 6)
    env_m_hi = round(max(0.001, M * 3.0), 4)

    morph_secondary_name = "morph_fleeced_to_shorn" if slug == "ovis-aries" else "morph_forage_graze_posture"

    tail_vibe = f"""
let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{
    mesh: assembly.mesh, mode: "decimate", target_triangles: 4800, max_error: {round(max(0.00002, min(W, H) * 0.015), 6)}
}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{
    mesh: frame_mesh, iterations: 4
}});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{
    mesh: frame_mesh, uvs: unwrapped.uvs
}});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 512, seed: {seed}, tint: [{tint[0]:.3f}, {tint[1]:.3f}, {tint[2]:.3f}], contrast: 0.28, relief: 0.004,
    bands: [28, 4], band_strength: 0.34, roughness: {rough:.2f}, metallic: 0.0
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [{tint[0]:.3f}, {tint[1]:.3f}, {tint[2]:.3f}],
    roughness: {rough:.2f}, metallic: 0.0, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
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

// Zoological Axial + Appendicular SKL2 Biomechanical Rig
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{
    source: pbr_base,
    joints: [
        {{ iri: "{iri}#joint_pelvis_root", swing_twist_rad: [0.45, 0.45, -0.35, 0.35], solver_regime: 0, bone_length_m: {round(max(0.002, H*0.25),5)}, segment_mass_kg: {round(max(0.001, M*0.38),5)}, epistemic_tier: 1, confidence_q8: 245 }},
        {{ iri: "{iri}#joint_thoracic_spine", parent: 0, swing_twist_rad: [0.35, 0.35, -0.25, 0.25], solver_regime: 0, bone_length_m: {round(max(0.002, L*0.28),5)}, segment_mass_kg: {round(max(0.001, M*0.28),5)}, epistemic_tier: 1, confidence_q8: 242 }},
        {{ iri: "{iri}#joint_cervical_neck", parent: 1, swing_twist_rad: [0.65, 0.65, -0.50, 0.50], solver_regime: 0, bone_length_m: {round(max(0.002, L*0.18),5)}, segment_mass_kg: {round(max(0.001, M*0.10),5)}, epistemic_tier: 1, confidence_q8: 240 }},
        {{ iri: "{iri}#joint_cranium_jaw", parent: 2, swing_twist_rad: [0.55, 0.55, -0.45, 0.45], solver_regime: 0, bone_length_m: {round(max(0.002, L*0.14),5)}, segment_mass_kg: {round(max(0.001, M*0.08),5)}, epistemic_tier: 1, confidence_q8: 240 }},
        {{ iri: "{iri}#joint_appendage_left", parent: 0, swing_twist_rad: [0.85, 0.65, -0.35, 0.35], solver_regime: 0, bone_length_m: {round(max(0.002, H*0.45),5)}, segment_mass_kg: {round(max(0.001, M*0.06),5)}, epistemic_tier: 1, confidence_q8: 238 }},
        {{ iri: "{iri}#joint_appendage_right", parent: 0, swing_twist_rad: [0.85, 0.65, -0.35, 0.35], solver_regime: 0, bone_length_m: {round(max(0.002, H*0.45),5)}, segment_mass_kg: {round(max(0.001, M*0.06),5)}, epistemic_tier: 1, confidence_q8: 238 }},
        {{ iri: "{iri}#joint_caudal_tail", parent: 0, swing_twist_rad: [0.55, 0.55, -0.35, 0.35], solver_regime: 1, bone_length_m: {round(max(0.002, L*0.24),5)}, segment_mass_kg: {round(max(0.001, M*0.04),5)}, epistemic_tier: 1, confidence_q8: 235 }}
    ]
}});

let rig_binds = [
    {{ iri: "{iri}#joint_pelvis_root", world_position_m: [0.0, {round(H*0.45,5)}, {round(-L*0.12,5)}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_thoracic_spine", world_position_m: [0.0, {round(H*0.52,5)}, {round(L*0.10,5)}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_cervical_neck", world_position_m: [0.0, {round(H*0.68,5)}, {round(L*0.24,5)}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_cranium_jaw", world_position_m: [0.0, {round(H*0.80,5)}, {round(L*0.34,5)}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_appendage_left", world_position_m: [{round(-W*0.30,5)}, {round(H*0.15,5)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_appendage_right", world_position_m: [{round(W*0.30,5)}, {round(H*0.15,5)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_caudal_tail", world_position_m: [0.0, {round(H*0.35,5)}, {round(-L*0.35,5)}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }}
];

let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {round(max(0.05, max(H, L) * 0.30), 4)}, actor_group_iri: "{iri}#joint_pelvis_root", context_iri: "{iri}"
}});

let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {round(max(0.05, max(H, L) * 0.30), 4)}, actor_group_iri: "{iri}#joint_pelvis_root", context_iri: "{iri}",
    morph_targets: [
        {{
            iri: "{iri}#morph_respiratory_ribcage_expansion",
            deltas: [
                {{ vertex: 0, position_m: [{round(max(0.0002, W*0.03),5)}, {round(max(0.0002, H*0.02),5)}, 0.0] }},
                {{ vertex: 1, position_m: [{round(-max(0.0002, W*0.03),5)}, {round(max(0.0002, H*0.02),5)}, 0.0] }}
            ]
        }},
        {{
            iri: "{iri}#{morph_secondary_name}",
            deltas: [
                {{ vertex: 2, position_m: [0.0, {round(-max(0.0004, H*0.08),5)}, {round(max(0.0003, L*0.04),5)}] }},
                {{ vertex: 3, position_m: [0.0, {round(-max(0.0003, H*0.06),5)}, 0.0] }}
            ]
        }},
        {{
            iri: "{iri}#morph_vocal_gular_call",
            deltas: [
                {{ vertex: 4, position_m: [0.0, {round(max(0.0002, H*0.03),5)}, {round(max(0.0002, L*0.02),5)}] }}
            ]
        }}
    ]
}});

let pheno_female = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {round(max(0.05, M * 0.88), 4)}, rest_height_m: {round(max(0.002, H), 5)}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: {round(-0.02 * max(0.002, H), 6)}, initial_spring_velocity_m_s: 0.0
}});
let pheno_male = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {round(max(0.06, M * 1.12), 4)}, rest_height_m: {round(max(0.002, H), 5)}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: {round(0.025 * max(0.002, H), 6)}, initial_spring_velocity_m_s: 0.0
}});

let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{ length_m: [0.0001, {round(max(0.2, env_l),4)}], width_m: [0.0001, {round(max(0.2, env_xy),4)}], height_m: [0.0001, {round(max(0.2, env_h),4)}], mass_kg: [{round(min(0.000001, env_m_lo),7)}, {round(max(0.1, env_m_hi),4)}] }},
    frame_mass_kg: {round(max(0.0001, M), 5)},
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: {round(max(0.0001, M), 5)} }},
        {{ mesh: pheno_female.mesh, mass_kg: {round(max(0.00008, M * 0.88), 5)} }},
        {{ mesh: pheno_male.mesh, mass_kg: {round(max(0.00012, M * 1.12), 5)} }}
    ],
    mode_count: 2,
    affordances: [
        {{ action_iri: "{iri}#act_locomote_and_forage", anchor_joint_iri: "{iri}#joint_pelvis_root", capability_iri: "https://ecopunk.org/ontology/biosphere#TerrestrialOrArborealLocomotion", topic_iri: "https://ecopunk.org/topic/fauna_locomotion", category: "physical" }},
        {{ action_iri: "{iri}#act_graze_or_perch", anchor_joint_iri: "{iri}#joint_cranium_jaw", capability_iri: "https://ecopunk.org/ontology/biosphere#TrophicGrazeOrPerch", topic_iri: "https://ecopunk.org/topic/herbivore_bite_impulse", category: "biological" }},
        {{ action_iri: "{iri}#act_acoustic_vocalization", anchor_joint_iri: "{iri}#joint_cervical_neck", capability_iri: "https://ecopunk.org/ontology/biosphere#BioacousticCall", topic_iri: "https://ecopunk.org/topic/fauna_vocalization", category: "sensing" }}
    ],
    developmental_keyframes: [
        {{ age_days: 1.0, stage: 0, crown_scale: 0.14, trunk_scale: 0.14, lai_multiplier: 0.10 }},
        {{ age_days: 60.0, stage: 1, crown_scale: 0.48, trunk_scale: 0.50, lai_multiplier: 0.55 }},
        {{ age_days: 730.0, stage: 2, crown_scale: 1.00, trunk_scale: 1.00, lai_multiplier: 1.00 }},
        {{ age_days: 3285.0, stage: 3, crown_scale: 0.96, trunk_scale: 0.98, lai_multiplier: 0.85 }},
        {{ age_days: 4000.0, stage: 4, crown_scale: 0.92, trunk_scale: 0.92, lai_multiplier: 0.05 }}
    ]
}});

let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [
        {{
            graph_iri: "{iri}#foot_perch_and_foraging_sockets",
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

let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: {round(max(0.00005, min(W, H) * 0.03), 6)} }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 450, max_error: {round(max(0.0001, min(W, H) * 0.08), 6)} }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});

let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [{lat}, {lon}], base_elevation_m: {elev}, grid_side: 16, record_mode: "strata",
    strokes: [{{ op: "smooth", x: 8.0, y: 8.0, radius: 6.5, strength: 0.25, falloff: "gaussian" }}]
}});

let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [{round(-W*0.6,4)}, -0.02, {round(-L*0.6,4)}], voxel_size: {round(max(0.005, max(L,H)*0.35),4)}, grid_dims: [3, 3, 3], epoch_s: 1732060800.0,
    sources: [
        {{ position: [0.0, {round(H*0.5,4)}, 0.0], e_amplitude: [28.0, 12.0, 18.0], wavelength_nm: 9800.0, phase: 0.0, stokes: [0.16, 0.0, 0.0] }},
        {{ position: [0.0, {round(H*0.75,4)}, {round(L*0.25,4)}], e_amplitude: [18.0, 8.0, 12.0], wavelength_nm: 9600.0, phase: 0.2, stokes: [0.12, 0.0, 0.0] }}
    ],
    constitutive: {{ epsilon_r: 42.0, mu_r: 1.0, conductivity_s_per_m: 0.52, model: "metabolic_bioelectric_thermal_plume", label: "{sci_full} metabolic & bioelectric EMF" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "x", slice_index: 1, width: 256, height: 256, exposure: 0.25 }});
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
    {{ key: "{qac_key}", resource: {qac_var} }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "pelage-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "pelage-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "pelage-orm.png", resource: surface_pbr_set.orm }}
] }};
"""
    (repo / "source" / f"{slug}.vibe").write_text(prefix_vibe + tail_vibe, encoding="utf-8")

    # source/actuation.vibe
    actuation_vibe = f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {sci_full} ({spec['common']}) — Ground/Perch IK, Locomotion, Grazing/Foraging & Tiny-LLM Observation Bridge
pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, terrain_slope_x: f64, sex_morph_index: f64, age_days: f64) {{
    let scale = clamp(0.18 + 0.82 * clamp(age_days / 730.0, 0.0, 1.0), 0.18, 1.05);
    return {{
        foot_contact_y: terrain_y,
        pelvis_pitch_rad: clamp(terrain_slope_x * 0.45, -0.35, 0.35),
        ssm1_sex_dimorphism_pc0: (sex_morph_index - 0.5) * 0.8,
        developmental_scale: scale
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, foraging_active: f64, vocalizing: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.45 * time_s);
    let stride = clamp(speed_ms / 3.5, 0.0, 1.0) * math.sin(two_pi * 2.1 * time_s);
    return {{
        morph_respiratory_ribcage_expansion: breath * 0.35,
        {morph_secondary_name}: clamp(foraging_active, 0.0, 1.0),
        morph_vocal_gular_call: clamp(vocalizing, 0.0, 1.0),
        limb_stride_swing_rad: stride * 0.55
    }};
}}

pure fn summarize_observation(satiety_01: f64, hydration_01: f64, social_flock_count: f64) {{
    return {{
        taxon_iri: "{iri}",
        domestication_status: "{spec['dom']}",
        satiety_01: satiety_01,
        hydration_01: hydration_01,
        social_flock_count: social_flock_count
    }};
}}

let sample = on_tick(1.2, 0.8, 1.0, 0.0);
"""
    (repo / "source" / "actuation.vibe").write_text(actuation_vibe, encoding="utf-8")

    prog_yaml = f'progenitor_taxon: {json.dumps(spec["progenitor"])}\n' if spec.get("progenitor") else ""
    prog_n3 = f'    ecopunk:progenitorTaxon {json.dumps(spec["progenitor"])} ;\n' if spec.get("progenitor") else ""
    house_n3 = f'    ecopunk:compatibleEnclosure <{spec["housing_ref"]}> ;\n' if spec.get("housing_ref") else ""

    manifest_yaml = f"""---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
  ecopunk: "https://ecopunk.org/ontology/biosphere#"
  dwc: "http://rs.tdwg.org/dwc/terms/"
  uberon: "http://purl.obolibrary.org/obo/UBERON_"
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
{prog_yaml}epistemic_zone: "empirical"
embodiment_mode: "holographic_10d_v2"
fiction: false
quality_profile: "production16"
export_ai_tools: true
dct:creator: "Timothy Charles Holborn"
dct:license: "https://creativecommons.org/licenses/by-nc-nd/4.0/"
biodiversity_identifiers:
  scientific_name: {json.dumps(sci_full)}
  family: {json.dumps(family)}
  order: {json.dumps(order_name)}
  afd_concept_iri: {json.dumps(afd_url)}
  gbif_usage_key: {gbif_key}
  ala_occurrence_count: {ala_occ}
dimensions_si:
  height_m: {H}
  body_length_m: {L}
  body_width_m: {W}
  adult_mass_kg: {M}
  body_temperature_c: {spec['temp_c']}
  basal_metabolic_rate_w: {spec['bmr_w']}
twin_family_manifest:
  sex_morphs: {json.dumps(spec['sex_morphs'])}
  lifecycle_stages:
    - stage: "SeedOrSpore"
      age_days: 0.0
      scale: 0.08
    - stage: "Juvenile"
      age_days: 60.0
      scale: 0.48
    - stage: "Adult"
      age_days: 730.0
      scale: 1.00
    - stage: "Senescent"
      age_days: 3285.0
      scale: 0.96
    - stage: "Deceased"
      age_days: 4000.0
      scale: 0.92
  procedural_seed_cohorts: [101, 202, 303, 404]
representation_profiles:
  - id: "film"
    resource: "dist/{slug}-pbr.10d"
  - id: "open_world_game"
    resource: "dist/lods/lod0.10d"
  - id: "cartoon"
    resource: "dist/lods/lod1.10d"
multiscale_strata:
  L0_Continuum: "substrate_contact_and_burrow_or_pasture_horizon_m64"
  L1_RigidArticulated: "skl2_axial_appendicular_dqs_biomechanical_rig"
  L2_SoftBodyFluid: "respiratory_pelage_and_foraging_soft_tissue_mrp1"
  L3_MolecularChemical: "keratin_collagen_atp_metabolic_energetics"
  L4_CellularBiological: "myocyte_sarcomere_and_mechanoreceptor_afferents"
  L5_EcologicalGeomorphic: "trophic_grazing_seed_dispersal_and_nutrient_cycling"
  L6_QuantumPhysics: "avian_cryptochrome_radical_pair_and_mitochondrial_electron_transport"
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
    qualia:stratumL0 "substrate_contact_and_burrow_or_pasture_horizon_m64" ;
    qualia:stratumL1 "skl2_axial_appendicular_dqs_biomechanical_rig" ;
    qualia:stratumL2 "respiratory_pelage_and_foraging_soft_tissue_mrp1" ;
    qualia:stratumL3 "keratin_collagen_atp_metabolic_energetics" ;
    qualia:stratumL4 "myocyte_sarcomere_and_mechanoreceptor_afferents" ;
    qualia:stratumL5 "trophic_grazing_seed_dispersal_and_nutrient_cycling" ;
    qualia:stratumL6QuantumPhysics "avian_cryptochrome_radical_pair_and_mitochondrial_electron_transport" .
"""
    (repo / "ontology" / "index.n3").write_text(index_n3, encoding="utf-8")

    graze_triples = "\n".join(f"<{iri}> ecopunk:canGrazeTaxon <https://ecopunk.org/entity/taxa/{p}> ." for p in spec["grazes"])
    perch_triples = "\n".join(f"<{iri}> ecopunk:canPerchOnTaxon <https://ecopunk.org/entity/taxa/{p}> ." for p in spec["perches"])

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
    dwc:taxonConceptID <{afd_url}> ;
    ecopunk:gbifUsageKey "{gbif_key}"^^xsd:integer ;
    ecopunk:alaOccurrenceCount "{ala_occ}"^^xsd:integer ;
    ecopunk:domesticationStatus "{spec['dom']}" ;
{prog_n3}{house_n3}    ecopunk:adultHeightM "{H}"^^xsd:double ;
    ecopunk:adultLengthM "{L}"^^xsd:double ;
    ecopunk:adultMassKg "{M}"^^xsd:double ;
    ecopunk:coreBodyTempC "{spec['temp_c']}"^^xsd:double ;
    ecopunk:basalMetabolicRateW "{spec['bmr_w']}"^^xsd:double ;
    prov:wasDerivedFrom <{afd_url}> .

{graze_triples}
{perch_triples}

{{
    ?animal ecopunk:taxon <{iri}> ;
            ecopunk:grazesTarget ?plant .
    ?plant ecopunk:taxon ?plantTaxon .
    <{iri}> ecopunk:canGrazeTaxon ?plantTaxon .
}} => {{
    ?animal ecopunk:activatesMorph <{iri}#{morph_secondary_name}> .
    ?plant ecopunk:receivesDefoliationImpulse "0.18"^^xsd:double .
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
    for fn in ["turnaround.png", "blueprint.svg", "spectral-slice.png", "pelage-albedo.png", "pelage-normal.png", "pelage-orm.png"]:
        if (dist / fn).exists():
            shutil.copy2(dist / fn, repo / "previews" / fn)
    shutil.rmtree(stage)

    vfy = subprocess.run([SYNTH_EXE, "verify-outputs", str(dist)], capture_output=True, text=True)
    if vfy.returncode != 0:
        raise RuntimeError(f"verify-outputs failed for {slug}: {vfy.stdout}\n{vfy.stderr}")

    p10d = parse_10d_binary(dist / f"{slug}-pbr.10d")
    phmc = parse_hmc_binary(dist / f"{slug}.hmc")
    print(f"[OK] {slug:<26} dom={spec['dom']:<24} M={M:>7.3f}kg 10d={p10d['bytes']//1024:>4}KiB UV01={p10d['has_uv01']} MAT4={p10d['has_materials']} SKL={p10d['skl_magic']} EONT={p10d['eont_affordance_count']} HMC={phmc['mib']:.2f}MiB")


def _extract_glb_positions(glb_path: Path) -> list[tuple[float, float, float]]:
    raw = glb_path.read_bytes()
    jlen = struct.unpack_from("<I", raw, 12)[0]
    j = json.loads(raw[20 : 20 + jlen])
    bin_off = 20 + jlen + 8
    acc = j["accessors"][0]
    bv = j["bufferViews"][acc["bufferView"]]
    start = bin_off + bv.get("byteOffset", 0)
    cnt = acc["count"]
    return [struct.unpack_from("<fff", raw, start + 12 * i) for i in range(cnt)]


def _build_landscape_manifold_vibe(slug: str, title: str, glb_path: Path) -> tuple[str, bytes | None]:
    verts = _extract_glb_positions(glb_path)
    if slug == "cotter-bend-terrain":
        # Exact 176 x 107 Copernicus DEM grid -> cotter-height.f32 + closed stratigraphic DEM block + bedrock basement
        cols = 176
        rows = len(verts) // cols
        height_bytes = struct.pack(f"<{len(verts)}f", *(v[1] for v in verts))
        xs = list(range(0, cols, 4))
        if xs[-1] != cols - 1:
            xs.append(cols - 1)
        zs = list(range(0, rows, 4))
        if zs[-1] != rows - 1:
            zs.append(rows - 1)
        top_secs = []
        bed_secs = []
        for r in zs:
            upper = [[round(verts[r * cols + c][0], 2), round(verts[r * cols + c][1], 2), round(verts[r * cols + c][2], 2)] for c in xs]
            regolith_base = [[round(verts[r * cols + c][0], 2), 0.0, round(verts[r * cols + c][2], 2)] for c in reversed(xs)]
            top_secs.append(upper + regolith_base)
            bed_top = [[round(verts[r * cols + c][0], 2), 0.0, round(verts[r * cols + c][2], 2)] for c in xs]
            bed_bot = [[round(verts[r * cols + c][0], 2), -35.0, round(verts[r * cols + c][2], 2)] for c in reversed(xs)]
            bed_secs.append(bed_top + bed_bot)
        src = f"""let m_regolith = capability.invoke("hypermedia.manifold.loft", {{ sections: {fmt(top_secs)}, interpolation: "linear", samples: 1, caps: true }});
let m_bedrock = capability.invoke("hypermedia.manifold.loft", {{ sections: {fmt(bed_secs)}, interpolation: "linear", samples: 1, caps: true }});
let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "{title}",
    parts: [
        {{ key: "catchment_regolith_relief", mesh: m_regolith, semantic_id: "ENVO:00000191#cotter_regolith_topsoil", color: [0.34, 0.43, 0.25, 1.0], roughness: 0.84, metallic: 0.0, shading: "smooth" }},
        {{ key: "subterranean_bedrock_datum", mesh: m_bedrock, parent: "catchment_regolith_relief", semantic_id: "ENVO:00002010#cotter_bedrock_basement", color: [0.36, 0.31, 0.26, 1.0], roughness: 0.92, metallic: 0.0, shading: "flat" }}
    ]
}});
let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{
    mesh: assembly.mesh, mode: "decimate", target_triangles: 5200, max_error: 0.5
}});"""
        return src, height_bytes
    else:
        # Exact OSM Cotter River & Paddy's River left/right bank strips -> closed 3D channel prism lofts with thalweg bed
        pairs = [(verts[2 * i], verts[2 * i + 1]) for i in range(len(verts) // 2)]
        reaches = []
        cur = [pairs[0]]
        for lp, rp in pairs[1:]:
            prev_mid = mul(add(cur[-1][0], cur[-1][1]), 0.5)
            mid = mul(add(lp, rp), 0.5)
            dv = sub(mid, prev_mid)
            d = math.sqrt(dot(dv, dv))
            if d > 24.0:
                if len(cur) >= 3:
                    reaches.append(cur)
                cur = [(lp, rp)]
            elif d >= 2.5:
                cur.append((lp, rp))
        if len(cur) >= 3:
            reaches.append(cur)

        loft_lines = []
        part_items = []
        reach_names = ["cotter_mainstem_channel", "cotter_bend_pool_reach", "paddys_river_confluence"]
        for ridx, reach in enumerate(reaches):
            step = max(1, len(reach) // 48)
            idxs = list(range(0, len(reach), step))
            if idxs[-1] != len(reach) - 1:
                idxs.append(len(reach) - 1)
            secs = []
            for ii in idxs:
                lp, rp = reach[ii]
                mid = mul(add(lp, rp), 0.5)
                ml = add(mul(lp, 0.55), mul(mid, 0.45))
                mr = add(mul(rp, 0.55), mul(mid, 0.45))
                ring_pts = [
                    [round(lp[0], 2), round(lp[1], 2), round(lp[2], 2)],
                    [round(mid[0], 2), round(mid[1] + 0.06, 2), round(mid[2], 2)],
                    [round(rp[0], 2), round(rp[1], 2), round(rp[2], 2)],
                    [round(mr[0], 2), round(mid[1] - 1.35, 2), round(mr[2], 2)],
                    [round(mid[0], 2), round(mid[1] - 1.85, 2), round(mid[2], 2)],
                    [round(ml[0], 2), round(mid[1] - 1.35, 2), round(ml[2], 2)],
                ]
                secs.append(ring_pts)
            rkey = reach_names[ridx] if ridx < len(reach_names) else f"river_reach_{ridx}"
            loft_lines.append(f'let m_reach_{ridx} = capability.invoke("hypermedia.manifold.loft", {{ sections: {fmt(secs)}, interpolation: "linear", samples: 1, caps: true }});')
            parent_clause = "" if ridx == 0 else f'parent: "{reach_names[0]}", '
            part_items.append(
                f'        {{ key: "{rkey}", mesh: m_reach_{ridx}, {parent_clause}semantic_id: "ENVO:00000022#{rkey}", color: [0.11, 0.34, 0.41, 1.0], roughness: 0.16, metallic: 0.02, shading: "smooth" }}'
            )
        parts_joined = ",\n".join(part_items)
        src = "\n".join(loft_lines) + f"""
let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "{title}",
    parts: [
{parts_joined}
    ]
}});
let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{
    mesh: assembly.mesh, mode: "decimate", target_triangles: 4200, max_error: 0.25
}});"""
        return src, None


def seal_landscape_twin(slug: str):
    """Upgrade cotter-bend-terrain & cotter-bend-river with full GTOP boundary semantics,
    subterranean bedrock/water-table .m64 horizons, UV01+MAT4 BSDF PBR, SKL2/MRP1/EONT, and QBDL v1 .hmc!"""
    is_terrain = slug == "cotter-bend-terrain"
    repo = ECO / slug
    iri = "https://ecopunk.org/entity/landscape/cotter-bend-terrain" if is_terrain else "https://ecopunk.org/entity/hydrology/cotter-bend-river"
    glb_name = "cotter-terrain.glb" if is_terrain else "cotter-river.glb"
    vibe_name = "cotter-terrain.vibe" if is_terrain else "cotter-river.vibe"
    title = "Cotter Bend Catchment Terrain & Subterranean Root-Boundary Datum" if is_terrain else "Cotter River Reach Channel & Flood-Stage Surface"
    tint = [0.38, 0.44, 0.28] if is_terrain else [0.14, 0.34, 0.42]
    rough = 0.84 if is_terrain else 0.16

    for sub_ in ("source", "ontology", ".synth", "previews"):
        (repo / sub_).mkdir(parents=True, exist_ok=True)
    stage = repo / ".synth" / "stage"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True, exist_ok=True)

    manifold_block, height_bytes = _build_landscape_manifold_vibe(slug, title, repo / "source" / "inputs" / glb_name)
    height_bak = None
    if height_bytes is not None:
        height_bak = stage / "cotter-height.f32"
        height_bak.write_bytes(height_bytes)

    vibe_src = f"""// {title}
requires [capability("capability.invoke")];

{manifold_block}
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{ mesh: frame_mesh, iterations: 4 }});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{ mesh: frame_mesh, uvs: unwrapped.uvs }});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 512, seed: {4101 if is_terrain else 4102}, tint: [{tint[0]}, {tint[1]}, {tint[2]}], contrast: 0.30, relief: 0.008,
    bands: [16, 4], band_strength: 0.32, roughness: {rough}, metallic: 0.0
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [{tint[0]}, {tint[1]}, {tint[2]}],
    roughness: {rough}, metallic: 0.0, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,
    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,
    albedo: surface_maps.colour, entity_iri: "{iri}", topology: true, spatial_index: true
}});

let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{
    source: pbr_base,
    joints: [
        {{ iri: "{iri}#joint_catchment_datum", swing_twist_rad: [0.02, 0.02, -0.01, 0.01], solver_regime: 0, bone_length_m: 10.0, segment_mass_kg: 100000.0, epistemic_tier: 1, confidence_q8: 250 }},
        {{ iri: "{iri}#joint_riparian_boundary_zone", parent: 0, swing_twist_rad: [0.05, 0.05, -0.02, 0.02], solver_regime: 1, bone_length_m: 25.0, segment_mass_kg: 25000.0, epistemic_tier: 1, confidence_q8: 245 }},
        {{ iri: "{iri}#joint_thalweg_or_bedrock_horizon", parent: 0, swing_twist_rad: [0.05, 0.05, -0.02, 0.02], solver_regime: 1, bone_length_m: 15.0, segment_mass_kg: 25000.0, epistemic_tier: 1, confidence_q8: 245 }}
    ]
}});
let rig_binds = [
    {{ iri: "{iri}#joint_catchment_datum", world_position_m: [0.0, 0.0, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_riparian_boundary_zone", world_position_m: [12.0, 1.5, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_thalweg_or_bedrock_horizon", world_position_m: [0.0, -3.5, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }}
];
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: 120.0, actor_group_iri: "{iri}#joint_catchment_datum", context_iri: "{iri}"
}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: 120.0, actor_group_iri: "{iri}#joint_catchment_datum", context_iri: "{iri}",
    morph_targets: [
        {{
            iri: "{iri}#morph_hydrological_stage_shift",
            deltas: [{{ vertex: 0, position_m: [0.0, 1.25, 0.0] }}, {{ vertex: 1, position_m: [0.0, 1.25, 0.0] }}]
        }},
        {{
            iri: "{iri}#morph_bank_erosion_deposition",
            deltas: [{{ vertex: 2, position_m: [0.0, -0.35, 0.0] }}]
        }}
    ]
}});
let pheno_drought = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 4, step_s: 0.02, mass_kg: 120000.0, rest_height_m: 40.0, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: -0.45, initial_spring_velocity_m_s: 0.0
}});
let pheno_flood = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 4, step_s: 0.02, mass_kg: 160000.0, rest_height_m: 40.0, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: 0.85, initial_spring_velocity_m_s: 0.0
}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{ length_m: [1.0, 5000.0], width_m: [1.0, 5000.0], height_m: [0.5, 1200.0], mass_kg: [100.0, 500000000.0] }},
    frame_mass_kg: 150000.0,
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: 150000.0 }},
        {{ mesh: pheno_drought.mesh, mass_kg: 120000.0 }},
        {{ mesh: pheno_flood.mesh, mass_kg: 160000.0 }}
    ],
    mode_count: 2,
    affordances: [
        {{ action_iri: "{iri}#act_enforce_root_boundary_clamp", anchor_joint_iri: "{iri}#joint_thalweg_or_bedrock_horizon", capability_iri: "https://ecopunk.org/ontology/biosphere#SubterraneanRootBoundaryClamp", topic_iri: "https://ecopunk.org/topic/terrain_root_clamp", category: "physical" }},
        {{ action_iri: "{iri}#act_modulate_riparian_flood_stage", anchor_joint_iri: "{iri}#joint_riparian_boundary_zone", capability_iri: "https://ecopunk.org/ontology/biosphere#RiparianHydrologicalStage", topic_iri: "https://ecopunk.org/topic/river_stage_shift", category: "sensing" }}
    ],
    developmental_keyframes: [
        {{ age_days: 0.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }},
        {{ age_days: 36500.0, stage: 3, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }}
    ]
}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [
        {{
            graph_iri: "{iri}#riparian_thalweg_and_bedrock_boundaries",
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
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 1800, max_error: 0.15 }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 600, max_error: 0.45 }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});

let strata_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [-35.324, 148.948], base_elevation_m: 532.0, grid_side: 32, record_mode: "strata",
    strokes: [
        {{ op: "raise", x: 6.0, y: 22.0, radius: 10.0, strength: 4.2, falloff: "gaussian" }},
        {{ op: "smooth", x: 16.0, y: 16.0, radius: 12.0, strength: 0.45, falloff: "gaussian" }}
    ]
}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [-250.0, -15.0, -250.0], voxel_size: 125.0, grid_dims: [4, 2, 4], epoch_s: 1732060800.0,
    sources: [{{ position: [0.0, 25.0, 0.0], e_amplitude: [1.5, 2.2, 0.8], wavelength_nm: 555.0, phase: 0.0, stokes: [0.14, 0.04, 0.0] }}],
    dipoles: [{{ position: [0.0, -4.5, 0.0], dipole_moment: [0.12, 0.25, -0.08], carrier_hz: 7.83, potential_v: -0.085, label: "telluric_riparian_streaming_potential" }}],
    constitutive: {{ epsilon_r: {15.5 if is_terrain else 78.4}, mu_r: 1.0, conductivity_s_per_m: {0.042 if is_terrain else 0.018}, model: "catchment_telluric_hydrology", label: "{title} EMF" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "y", slice_index: 1, width: 256, height: 256, exposure: 1.4 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});

let mut asset = {{ files: [
    {{ key: "{slug}.10d", resource: eont_10d.container_10d }},
    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},
    {{ key: "lods/lod0.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod1.10d", resource: lod1_10d }},
    {{ key: "lods/lod2.10d", resource: lod2_10d }},
    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},
    {{ key: "{slug}-strata.m64", resource: strata_m64 }},
    {{ key: "{slug}-field.emf", resource: field_emf }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }}
] }};
"""
    (repo / "source" / vibe_name).write_text(vibe_src, encoding="utf-8")

    # source/actuation.vibe
    (repo / "source" / "actuation.vibe").write_text(f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {title} — Semantic Spatial Boundary Queries & Subterranean Root-Clamp Oracle
pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn query_root_boundary(surface_y_m: f64, slope_rad: f64, dist_to_thalweg_m: f64) {{
    let alluvial_bonus = clamp(1.8 - dist_to_thalweg_m / 45.0, 0.0, 1.8);
    let bedrock_depth_m = clamp(2.4 + alluvial_bonus - math.abs(slope_rad) * 1.6, 0.45, 6.5);
    let water_table_y_m = surface_y_m - clamp(dist_to_thalweg_m * 0.08, 0.15, 5.5);
    return {{
        max_root_y_m: surface_y_m - 0.02,
        min_bedrock_y_m: surface_y_m - bedrock_depth_m,
        water_table_y_m: water_table_y_m,
        in_riparian_corridor: dist_to_thalweg_m < 35.0
    }};
}}

let sample = query_root_boundary(534.2, 0.14, 18.0);
""", encoding="utf-8")

    domain_str = "landscape" if is_terrain else "hydrology"
    manifest_yaml = f"""---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
  ecopunk: "https://ecopunk.org/ontology/biosphere#"
  envo: "http://purl.obolibrary.org/obo/ENVO_"
  dct: "http://purl.org/dc/terms/"
"@id": "{iri}"
"@type":
  - "HypermediaAssetManifest"
  - "ecopunk:LandscapeBoundaryTwin"
schema_version: "yaml-ld-q42/v2"
name: "{slug}"
slug: "{slug}"
title: "{title}"
domain: "{domain_str}"
epistemic_zone: "empirical"
embodiment_mode: "holographic_10d_v2"
fiction: false
quality_profile: "production16"
export_ai_tools: true
dct:creator: "Timothy Charles Holborn"
dct:license: "https://creativecommons.org/licenses/by-nc-nd/4.0/"
spatial_boundaries:
  crs: "EPSG:7855 (GDA2020 / MGA Zone 55)"
  origin_lat_lon_elev: [-35.324, 148.948, 532.0]
  riparian_buffer_width_m: 35.0
  soil_a_horizon_depth_m: 0.35
  soil_b_horizon_depth_m: 1.85
  weathered_saprolite_bedrock_depth_m: 4.80
multiscale_strata:
  L0_Continuum: "copernicus_dem_slga_regolith_bedrock_and_thalweg_m64"
  L1_RigidArticulated: "gtop_spatial_boundary_zones_and_subterranean_root_clamp"
  L2_SoftBodyFluid: "shallow_water_discharge_and_bank_erosion_morph"
  L3_MolecularChemical: "alluvial_clay_cation_exchange_and_dissolved_oxygen"
  L4_CellularBiological: "hyporheic_biofilm_and_rhizosphere_microbiome"
  L5_EcologicalGeomorphic: "murrumbidgee_cotter_riparian_ecotone_zonation"
  L6_QuantumPhysics: "telluric_streaming_potential_and_water_vibrational_absorption"
"""
    (repo / "manifest.q42.yaml").write_text(manifest_yaml, encoding="utf-8")

    index_n3 = f"""@prefix qualia: <https://qualiadb.org/ontology/> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{iri}>
    a ecopunk:LandscapeBoundaryTwin ;
    dct:title "{title}" ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    ecopunk:riparianBufferWidthM "35.0"^^xsd:double ;
    ecopunk:bedrockHorizonDepthM "4.8"^^xsd:double ;
    qualia:stratumL0 "copernicus_dem_slga_regolith_bedrock_and_thalweg_m64" ;
    qualia:stratumL1 "gtop_spatial_boundary_zones_and_subterranean_root_clamp" ;
    qualia:stratumL2 "shallow_water_discharge_and_bank_erosion_morph" ;
    qualia:stratumL3 "alluvial_clay_cation_exchange_and_dissolved_oxygen" ;
    qualia:stratumL4 "hyporheic_biofilm_and_rhizosphere_microbiome" ;
    qualia:stratumL5 "murrumbidgee_cotter_riparian_ecotone_zonation" ;
    qualia:stratumL6QuantumPhysics "telluric_streaming_potential_and_water_vibrational_absorption" .
"""
    (repo / "ontology" / "index.n3").write_text(index_n3, encoding="utf-8")

    boundary_n3 = f"""@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix rcc8: <https://qualiadb.org/ontology/rcc8#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{iri}>
    a ecopunk:LandscapeBoundaryTwin ;
    ecopunk:hasSubterraneanHorizon <{iri}#horizon_topsoil_A> , <{iri}#horizon_subsoil_B> , <{iri}#horizon_bedrock_R> ;
    ecopunk:hasEcologicalZone <{iri}#zone_in_channel_macrophyte> , <{iri}#zone_riparian_gallery> , <{iri}#zone_box_gum_woodland_slope> ;
    rcc8:externallyConnected <{"https://ecopunk.org/entity/hydrology/cotter-bend-river" if is_terrain else "https://ecopunk.org/entity/landscape/cotter-bend-terrain"}> .

{{
    ?flora ecopunk:plantedOnTerrain <{iri}> ;
           ecopunk:rootCollarElevationM ?ySurface .
}} => {{
    ?flora ecopunk:maxRootVertexYM ?ySurface ;
           ecopunk:enforcesSlopedSubterraneanRootSkeleton true .
}} .
"""
    (repo / "ontology" / "boundary.n3").write_text(boundary_n3, encoding="utf-8")
    old_art = repo / "ontology" / "artefact.n3"
    if old_art.exists():
        old_art.unlink()

    for src_name, out_name in [("index.n3", "index.q42"), ("boundary.n3", "boundary.q42")]:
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
        "--source", str(repo / "source" / vibe_name),
        "--input", glb_name, "glb", str(repo / "source" / "inputs" / glb_name),
        "--input", "index_q42", "q42", str(stage / "index.q42"),
        "--input", "boundary_q42", "q42", str(stage / "boundary.q42"),
        "--out", str(stage / f"{slug}.hmc"),
        "--export-dir", str(dist),
    ], capture_output=True, text=True)
    if res.returncode != 0:
        raise RuntimeError(f"produce failed for {slug}:\n{res.stdout}\n{res.stderr}")

    shutil.copy2(stage / f"{slug}.hmc", dist / f"{slug}.hmc")
    shutil.copy2(stage / "index.q42", dist / "index.q42")
    shutil.copy2(stage / "boundary.q42", dist / "boundary.q42")
    if height_bak and height_bak.exists():
        shutil.copy2(height_bak, dist / "cotter-height.f32")
    for fn in ["turnaround.png", "blueprint.svg", "spectral-slice.png"]:
        if (dist / fn).exists():
            shutil.copy2(dist / fn, repo / "previews" / fn)
    shutil.rmtree(stage)

    vfy = subprocess.run([SYNTH_EXE, "verify-outputs", str(dist)], capture_output=True, text=True)
    if vfy.returncode != 0:
        raise RuntimeError(f"verify-outputs failed for {slug}: {vfy.stdout}\n{vfy.stderr}")

    p10d = parse_10d_binary(dist / f"{slug}-pbr.10d")
    phmc = parse_hmc_binary(dist / f"{slug}.hmc")
    print(f"[OK] {slug:<26} domain={domain_str:<18} 10d={p10d['bytes']//1024:>4}KiB UV01={p10d['has_uv01']} MAT4={p10d['has_materials']} SKL={p10d['skl_magic']} EONT={p10d['eont_affordance_count']} HMC={phmc['mib']:.2f}MiB")


def main():
    wanted = set(sys.argv[1:])
    for slug, spec in FAUNA_SPECS.items():
        if wanted and slug not in wanted:
            continue
        seal_fauna_species(slug, spec)
    for lslug in ("cotter-bend-terrain", "cotter-bend-river"):
        if wanted and lslug not in wanted:
            continue
        seal_landscape_twin(lslug)


if __name__ == "__main__":
    main()
