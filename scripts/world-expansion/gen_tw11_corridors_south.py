#!/usr/bin/env python3
"""TW-11: twelve standalone southern and tablelands highway corridor models.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured carriageway per directory. Writes only the slugs owned by
TW-11 under C:\\github\\poiesis and this generator. Produce/preview staging
stays create-only under C:\\github\\synth\\target-prod\\runs. Does not commit.

Each directory is a characteristic public-road segment (not a survey
alignment and not a multi-highway kit). Flora and fauna stay AREF sockets.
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

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")
PACKET = "TW-11"

BITUMEN = (0.12, 0.12, 0.13)
BITUMEN_WARM = (0.18, 0.13, 0.10)
BITUMEN_COOL = (0.14, 0.15, 0.17)
GRAVEL = (0.55, 0.50, 0.42)
GRAVEL_OCHRE = (0.64, 0.46, 0.28)
GRAVEL_GREY = (0.58, 0.58, 0.56)
WHITE = (0.94, 0.94, 0.91)
YELLOW = (0.90, 0.74, 0.12)
GREEN = (0.05, 0.38, 0.20)
GOLD = (0.80, 0.64, 0.16)
RED = (0.72, 0.08, 0.07)
GALV = (0.70, 0.72, 0.74)
CONCRETE = (0.64, 0.63, 0.60)
ROCK = (0.46, 0.42, 0.38)
LIMESTONE = (0.80, 0.76, 0.66)
BASALT = (0.30, 0.31, 0.34)
AMBER = (0.95, 0.55, 0.08)
SOIL = (0.44, 0.32, 0.22)
SOIL_COOL = (0.38, 0.36, 0.32)
STEEL = (0.28, 0.30, 0.33)
DARK = (0.07, 0.08, 0.09)
RAIL = (0.55, 0.32, 0.22)
SLAB = (0.50, 0.51, 0.52)

CLIPS = [
    "beacon_dusk_flash",
    "vms_panel_cycle",
    "flood_gauge_rise",
    "wildlife_advisory_pulse",
]
TRIGGERS = [
    "trigger_corridor_waypoint_enter",
    "trigger_rest_bay_pullover",
    "trigger_wildlife_dusk_advisory",
    "trigger_epoch_roadworks_or_upgrade",
]
MORPHS = ["WetBitumenRainSheen", "BeaconLampEmissive"]
JOINTS = [
    ("datum", None, 0.02, 18.0, 40000.0),
    ("beacon_arm", 0, 0.70, 1.4, 8.0),
    ("vms_panel", 0, 0.45, 2.2, 35.0),
    ("flood_gauge", 0, 0.35, 2.0, 6.0),
    ("sign_face", 0, 0.20, 1.6, 18.0),
]


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _beam(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "beam", geom, rgb, rough, metal, semantic)


def _model(**kwargs):
    return kwargs


def _add(parts, kind, key, parent, geom, rgb, rough, metal, semantic):
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        if x1 < x0:
            x0, x1 = x1, x0
        if y1 < y0:
            y0, y1 = y1, y0
        if z1 < z0:
            z0, z1 = z1, z0
        y0 = max(0.0, y0)
        if (x1 - x0) < 0.03 or (y1 - y0) < 0.02 or (z1 - z0) < 0.03:
            return
        parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))
    elif kind == "cyl":
        parts.append(_cyl(key, parent, geom, rgb, rough, metal, semantic))
    else:
        parts.append(_beam(key, parent, geom, rgb, rough, metal, semantic))


def _half_width(spec: dict) -> float:
    return (spec["lanes"] * spec["lane_w"] + spec["median_w"]) * 0.5


def _dx(spec: dict, z: float) -> float:
    return spec["bend"] * (z / 18.0)


def _y_road(spec: dict, z: float) -> float:
    y = spec["formation_h"] + spec["grade"] * ((z + 18.0) / 36.0)
    if spec["sag"] and -6.0 <= z <= 6.0:
        y -= spec["sag"]
    return max(0.30, y)


def build_parts(spec: dict) -> list:
    """Articulated civil cross-section. y=0 is the formation toe. No organisms."""
    parts: list = []
    half = _half_width(spec)
    shoulder = spec["shoulder_w"]
    bend = abs(spec["bend"])
    left = half + shoulder + spec["batter_w"] + 1.6 + bend
    right = half + shoulder + spec["batter_w"] + 1.6 + bend
    if spec["cliff"] == "L":
        left += 3.8
    if spec["cliff"] == "R":
        right += 3.8
    if spec["rest"] == "L":
        left += 5.4
    if spec["rest"] == "R":
        right += 5.4
    if spec["overtake"]:
        right += 3.6
    if spec["sidewalk"]:
        left += 2.8
        right += 2.8
    _add(parts, "box", "subgrade", None, (-left, right, 0.0, 0.06, -18.0, 18.0), CONCRETE, 0.86, 0.04, "FormationPlinth")
    root = "subgrade"
    segs = [(-18.0, -6.0, 0), (-6.0, 6.0, 1), (6.0, 18.0, 2)]
    for z0, z1, index in segs:
        zmid = 0.5 * (z0 + z1)
        dx = _dx(spec, zmid)
        y_road = _y_road(spec, zmid)
        deck = spec["bridge"] and index == 1
        y_surf = y_road + (0.90 if deck else 0.0)
        x_asphalt0 = -half + dx
        x_asphalt1 = half + dx
        if spec["overtake"] and index == 1:
            x_asphalt1 += 3.5
        outer0 = x_asphalt0 - shoulder - 1.5
        outer1 = x_asphalt1 + shoulder + 1.5
        if not deck:
            _add(
                parts, "box", f"formation_{index}", root,
                (outer0 - spec["batter_w"], outer1 + spec["batter_w"], 0.06, y_surf - 0.08, z0, z1),
                spec["batter_rgb"], 0.9, 0.02, "CutFillBatter",
            )
        else:
            _add(
                parts, "box", f"abutment_a_{index}", root,
                (x_asphalt0 - 0.8, x_asphalt1 + 0.8, 0.06, y_surf, z0, z0 + 1.1),
                CONCRETE, 0.78, 0.06, "BridgeAbutment",
            )
            _add(
                parts, "box", f"abutment_b_{index}", root,
                (x_asphalt0 - 0.8, x_asphalt1 + 0.8, 0.06, y_surf, z1 - 1.1, z1),
                CONCRETE, 0.78, 0.06, "BridgeAbutment",
            )
            for pier, pz in (("p0", zmid - 2.2), ("p1", zmid + 2.2)):
                _add(
                    parts, "cyl", f"pier_{pier}", root,
                    (dx - half * 0.45, pz, 0.06, y_surf - 0.2, 0.38, 0.42),
                    CONCRETE, 0.74, 0.05, "BridgePier",
                )
                _add(
                    parts, "cyl", f"pier_{pier}b", root,
                    (dx + half * 0.45, pz, 0.06, y_surf - 0.2, 0.38, 0.42),
                    CONCRETE, 0.74, 0.05, "BridgePier",
                )
        _add(
            parts, "box", f"carriageway_{index}", root,
            (x_asphalt0, x_asphalt1, y_surf - 0.08, y_surf, z0 + 0.05, z1 - 0.05),
            spec["bitumen"], 0.62, 0.02, "CarriagewayLane",
        )
        _add(
            parts, "box", f"verge_l_{index}", root,
            (x_asphalt0 - shoulder - 2.4, x_asphalt0 - 0.15, y_surf, y_surf + 0.06, z0, z1),
            (0.08, 0.48, 0.18), 0.72, 0.02, "GravelShoulder",
        )
        _add(
            parts, "box", f"verge_r_{index}", root,
            (x_asphalt1 + 0.15, x_asphalt1 + shoulder + 2.4, y_surf, y_surf + 0.06, z0, z1),
            (0.10, 0.32, 0.68), 0.55, 0.04, "GravelShoulder",
        )
        _add(
            parts, "box", f"shoulder_l_{index}", root,
            (x_asphalt0 - shoulder, x_asphalt0, y_surf - 0.12, y_surf - 0.02, z0, z1),
            spec["gravel"], 0.92, 0.01, "GravelShoulder",
        )
        _add(
            parts, "box", f"shoulder_r_{index}", root,
            (x_asphalt1, x_asphalt1 + shoulder, y_surf - 0.12, y_surf - 0.02, z0, z1),
            spec["gravel"], 0.92, 0.01, "GravelShoulder",
        )
        _add(
            parts, "box", f"swale_l_{index}", root,
            (x_asphalt0 - shoulder - 1.45, x_asphalt0 - shoulder - 0.15, 0.06, 0.18, z0, z1),
            (0.34, 0.36, 0.34), 0.88, 0.02, "DrainageSwale",
        )
        _add(
            parts, "box", f"swale_r_{index}", root,
            (x_asphalt1 + shoulder + 0.15, x_asphalt1 + shoulder + 1.45, 0.06, 0.18, z0, z1),
            (0.34, 0.36, 0.34), 0.88, 0.02, "DrainageSwale",
        )
        _add(
            parts, "box", f"edge_l_{index}", root,
            (x_asphalt0 + 0.12, x_asphalt0 + 0.30, y_surf, y_surf + 0.025, z0 + 0.2, z1 - 0.2),
            WHITE, 0.35, 0.02, "LaneMarking",
        )
        _add(
            parts, "box", f"edge_r_{index}", root,
            (x_asphalt1 - 0.30, x_asphalt1 - 0.12, y_surf, y_surf + 0.025, z0 + 0.2, z1 - 0.2),
            WHITE, 0.35, 0.02, "LaneMarking",
        )
        mark = YELLOW if spec["barrier_line"] else WHITE
        _add(
            parts, "box", f"centre_{index}", root,
            (dx - 0.08, dx + 0.08, y_surf, y_surf + 0.025, zmid - 1.5, zmid + 1.5),
            mark, 0.35, 0.02, "LaneMarking",
        )
        if spec["median_w"] > 0.4 and not spec["rail"]:
            med = spec["median_w"] * 0.5
            _add(
                parts, "box", f"median_{index}", root,
                (dx - med, dx + med, y_surf, y_surf + (0.82 if spec["barrier"] else 0.04), z0 + 0.15, z1 - 0.15),
                CONCRETE, 0.7, 0.08, "ConcreteBarrier" if spec["barrier"] else "MedianPaved",
            )
        if spec["rail"] and index != 1:
            _add(
                parts, "box", f"railbed_{index}", root,
                (dx - 2.4, dx + 2.4, y_surf, y_surf + 0.12, z0, z1),
                SLAB, 0.8, 0.05, "LightRailSlab",
            )
            _add(
                parts, "box", f"rail_l_{index}", root,
                (dx - 0.75, dx - 0.62, y_surf + 0.12, y_surf + 0.22, z0, z1),
                STEEL, 0.35, 0.8, "LightRailTrack",
            )
            _add(
                parts, "box", f"rail_r_{index}", root,
                (dx + 0.62, dx + 0.75, y_surf + 0.12, y_surf + 0.22, z0, z1),
                STEEL, 0.35, 0.8, "LightRailTrack",
            )
        if spec["stub_barrier"] and index == 2:
            _add(
                parts, "box", "duplication_stub", root,
                (dx - 0.28, dx + 0.28, y_surf, y_surf + 0.78, z0 + 0.4, z1 - 0.3),
                CONCRETE, 0.72, 0.06, "ConcreteBarrier",
            )
        side_cut = spec["batter"]
        rise = min(float(spec["batter_h"]), 0.72)
        spread = float(spec["batter_w"]) * (1.85 if spec["batter_h"] > 1.1 else 1.05)
        toe = max(0.0, y_surf - 0.48)
        crest = y_surf + rise * 0.42
        if side_cut in ("L", "both") and crest - toe >= 0.08:
            _add(
                parts, "box", f"batter_l_{index}", root,
                (outer0 - spread - 0.45, outer0 - 0.12, toe, crest, z0, z1),
                spec["batter_rgb"], 0.93, 0.02, "CutFillBatter",
            )
        if side_cut in ("R", "both") and crest - toe >= 0.08:
            _add(
                parts, "box", f"batter_r_{index}", root,
                (outer1 + 0.12, outer1 + spread + 0.45, toe, crest, z0, z1),
                spec["batter_rgb"], 0.93, 0.02, "CutFillBatter",
            )
        if spec["guard"] in ("L", "both"):
            xg = x_asphalt0 - 0.35
            _add(
                parts, "beam", f"guard_l_{index}", root,
                (xg, y_surf + 0.55, z0 + 0.3, xg, y_surf + 0.55, z1 - 0.3, 0.09, 0.16),
                GALV, 0.38, 0.72, "Guardrail",
            )
        if spec["guard"] in ("R", "both"):
            xg = x_asphalt1 + 0.35
            _add(
                parts, "beam", f"guard_r_{index}", root,
                (xg, y_surf + 0.55, z0 + 0.3, xg, y_surf + 0.55, z1 - 0.3, 0.09, 0.16),
                GALV, 0.38, 0.72, "Guardrail",
            )
    if spec["cliff"]:
        sign = -1.0 if spec["cliff"] == "L" else 1.0
        cliff_vis = min(float(spec["cliff_h"]), 1.55)
        x_in = sign * (half + shoulder + 2.6)
        x_out = sign * (half + shoulder + 2.6 + 5.6)
        _add(
            parts, "box", "cliff_retaining_wall", root,
            (min(x_in, x_out), max(x_in, x_out), 0.06, cliff_vis, -17.5, 17.5),
            spec["cliff_rgb"], 0.88, 0.03, "CliffRetainingWall",
        )
        _add(
            parts, "box", "cliff_coping", root,
            (min(x_in, x_out) - 0.2, max(x_in, x_out) + 0.2, cliff_vis, cliff_vis + 0.22, -17.5, 17.5),
            CONCRETE, 0.7, 0.08, "CliffRetainingWall",
        )
    if spec["rest"]:
        sign = -1.0 if spec["rest"] == "L" else 1.0
        x0 = sign * (half + 0.2)
        x1 = sign * (half + shoulder + 5.2)
        _add(
            parts, "box", "rest_turnout_bay", root,
            (min(x0, x1), max(x0, x1), _y_road(spec, 2.0) - 0.08, _y_road(spec, 2.0), -2.0, 9.0),
            spec["bitumen"], 0.6, 0.02, "RestTurnoutBay",
        )
        _add(
            parts, "box", "rest_bay_kerb", root,
            (min(x0, x1), max(x0, x1), _y_road(spec, 2.0), _y_road(spec, 2.0) + 0.12, 8.6, 9.0),
            CONCRETE, 0.7, 0.05, "RestTurnoutBay",
        )
    # Road furniture, parented so beacon arm, VMS leaf, gauge and sign face are separate.
    y_b = _y_road(spec, 11.0)
    bx = half + shoulder + 0.8 + _dx(spec, 11.0)
    _add(parts, "cyl", "beacon_pole", root, (bx, 11.0, 0.06, y_b + 3.6, 0.08, 0.09), GALV, 0.4, 0.7, "WildlifeBeacon")
    _add(
        parts, "box", "beacon_arm", "beacon_pole",
        (bx - 1.35, bx + 0.05, y_b + 3.35, y_b + 3.52, 10.75, 11.25),
        GALV, 0.4, 0.65, "WildlifeBeacon",
    )
    _add(
        parts, "box", "beacon_lamp", "beacon_arm",
        (bx - 1.28, bx - 0.92, y_b + 3.15, y_b + 3.38, 10.82, 11.18),
        AMBER, 0.28, 0.15, "WildlifeBeacon",
    )
    _add(
        parts, "box", "beacon_solar", "beacon_arm",
        (bx - 0.85, bx - 0.15, y_b + 3.52, y_b + 3.62, 10.55, 11.45),
        DARK, 0.3, 0.4, "WildlifeBeacon",
    )
    gy = _y_road(spec, -8.0)
    gx = -half - shoulder - 0.9 + _dx(spec, -8.0)
    _add(
        parts, "box", "flood_gauge", root,
        (gx - 0.06, gx + 0.06, 0.06, spec["gauge_h"], -8.15, -7.85),
        WHITE, 0.4, 0.05, "FloodGauge",
    )
    for band, by in enumerate((0.35, 0.85, 1.35)):
        if by + 0.12 < spec["gauge_h"]:
            _add(
                parts, "box", f"gauge_band_{band}", "flood_gauge",
                (gx - 0.08, gx + 0.08, by, by + 0.12, -8.2, -7.8),
                RED, 0.4, 0.04, "FloodGauge",
            )
    sy = _y_road(spec, -12.0)
    sx = half + shoulder + 1.1 + _dx(spec, -12.0)
    _add(parts, "cyl", "sign_post_l", root, (sx - 0.7, -12.0, 0.06, sy + 2.15, 0.06, 0.07), GALV, 0.4, 0.6, "RouteSign")
    _add(parts, "cyl", "sign_post_r", root, (sx + 0.7, -12.0, 0.06, sy + 2.15, 0.06, 0.07), GALV, 0.4, 0.6, "RouteSign")
    board_w = spec["sign_w"]
    _add(
        parts, "box", "sign_face", "sign_post_l",
        (sx - board_w * 0.5, sx + board_w * 0.5, sy + 1.35, sy + 2.85, -12.12, -11.94),
        GREEN, 0.42, 0.08, "RouteSign",
    )
    _add(
        parts, "box", "sign_gold_band", "sign_face",
        (sx - board_w * 0.5, sx + board_w * 0.5, sy + 2.55, sy + 2.78, -12.16, -11.90),
        GOLD, 0.35, 0.35, "RouteSign",
    )
    _add(
        parts, "box", "route_shield", "sign_face",
        (sx - 0.28, sx + 0.28, sy + 1.55, sy + 2.15, -12.2, -11.88),
        WHITE, 0.35, 0.05, "RouteSign",
    )
    if spec["gantry"]:
        gy2 = _y_road(spec, 2.0)
        _add(parts, "box", "gantry_post_l", root, (-half - 0.3, -half + 0.05, 0.06, gy2 + 5.4, 1.85, 2.15), GALV, 0.4, 0.7, "VmsGantry")
        _add(parts, "box", "gantry_post_r", root, (half - 0.05, half + 0.3, 0.06, gy2 + 5.4, 1.85, 2.15), GALV, 0.4, 0.7, "VmsGantry")
        _add(
            parts, "box", "gantry_beam", "gantry_post_l",
            (-half, half, gy2 + 5.05, gy2 + 5.35, 1.8, 2.2),
            GALV, 0.38, 0.72, "VmsGantry",
        )
        _add(
            parts, "box", "vms_panel", "gantry_beam",
            (-1.6, 1.6, gy2 + 4.15, gy2 + 5.05, 1.7, 1.95),
            DARK, 0.25, 0.2, "VmsPanel",
        )
        _add(
            parts, "box", "vms_amber_bar", "vms_panel",
            (-1.35, 1.35, gy2 + 4.22, gy2 + 4.36, 1.62, 1.74),
            AMBER, 0.3, 0.1, "VmsPanel",
        )
    else:
        vy = _y_road(spec, 4.0)
        vx = -half - shoulder - 0.4 + _dx(spec, 4.0)
        _add(parts, "box", "vms_post", root, (vx - 0.08, vx + 0.08, 0.06, vy + 2.8, 3.85, 4.15), GALV, 0.4, 0.65, "VmsPanel")
        _add(
            parts, "box", "vms_panel", "vms_post",
            (vx - 0.05, vx + 0.95, vy + 1.7, vy + 2.55, 3.7, 3.92),
            DARK, 0.25, 0.2, "VmsPanel",
        )
        _add(
            parts, "box", "vms_amber_bar", "vms_panel",
            (vx, vx + 0.9, vy + 2.32, vy + 2.46, 3.6, 3.74),
            AMBER, 0.3, 0.1, "VmsPanel",
        )
    for index, z in enumerate((-14.0, -2.0, 10.0)):
        for side, sgn in (("l", -1.0), ("r", 1.0)):
            px = sgn * (half + shoulder * 0.55) + _dx(spec, z)
            py = _y_road(spec, z)
            _add(parts, "cyl", f"guide_{side}_{index}", root, (px, z, py, py + 0.85, 0.045, 0.05), WHITE, 0.35, 0.08, "Guidepost")
            _add(
                parts, "box", f"guide_cap_{side}_{index}", f"guide_{side}_{index}",
                (px - 0.06, px + 0.06, py + 0.62, py + 0.84, z - 0.06, z + 0.06),
                RED, 0.35, 0.05, "Guidepost",
            )
    _add(parts, "box", "planter_socket_a", root, (-half - 2.4, -half - 1.3, 0.06, 0.42, -16.2, -15.1), SOIL, 0.9, 0.02, "PlanterSocket")
    _add(parts, "box", "planter_socket_b", root, (half + 1.3, half + 2.4, 0.06, 0.42, 14.6, 15.7), SOIL, 0.9, 0.02, "PlanterSocket")
    _add(parts, "box", "stocking_socket", root, (-half - 2.2, -half - 0.6, 0.06, 0.22, 13.4, 15.2), CONCRETE, 0.8, 0.04, "StockingSocket")
    if spec["sidewalk"]:
        _add(parts, "box", "footpath_l", root, (-half - shoulder - 2.6, -half - shoulder, 0.06, _y_road(spec, 0.0) + 0.02, -17.6, 17.6), SLAB, 0.7, 0.04, "Footpath")
        _add(parts, "box", "footpath_r", root, (half + shoulder, half + shoulder + 2.6, 0.06, _y_road(spec, 0.0) + 0.02, -17.6, 17.6), SLAB, 0.7, 0.04, "Footpath")
    return parts


def _spec(**kwargs) -> dict:
    base = {
        "lanes": 2,
        "lane_w": 3.5,
        "median_w": 0.0,
        "shoulder_w": 1.6,
        "bend": 0.8,
        "grade": 0.05,
        "sag": 0.0,
        "formation_h": 0.42,
        "bitumen": BITUMEN,
        "gravel": GRAVEL,
        "batter": "both",
        "batter_h": 0.7,
        "batter_w": 1.8,
        "batter_rgb": SOIL,
        "barrier_line": False,
        "barrier": False,
        "rail": False,
        "stub_barrier": False,
        "bridge": False,
        "guard": "none",
        "cliff": None,
        "cliff_h": 0.0,
        "cliff_rgb": ROCK,
        "rest": None,
        "gantry": False,
        "overtake": False,
        "gauge_h": 1.8,
        "sign_w": 2.4,
        "sidewalk": False,
        "cut": 1.0,
        "batter_slope": 1.5,
        "gorge": 0.0,
        "coat": 0.04,
        "mass": 48000.0,
        "epoch_from": 2013,
        "epoch_to": 2026,
        "portals": False,
        "setback": False,
        "storeys": 1,
    }
    base.update(kwargs)
    base["length_m"] = 36.0
    base["road_w"] = base["lanes"] * base["lane_w"] + base["median_w"] + 2.0 * base["shoulder_w"]
    base["parts"] = build_parts(base)
    base["clips"] = list(CLIPS)
    base["triggers"] = list(TRIGGERS)
    base["morphs"] = list(MORPHS)
    base["joints"] = list(JOINTS)
    return base


def corridor_models() -> list[dict]:
    """Twelve public carriageway segments. Coarse route centroids are not dwellings."""
    return [
        _model(**_spec(
            slug="corridor-northbourne-commonwealth-axis",
            title="Northbourne and Commonwealth avenue axis",
            blurb="Wide urban public avenue with a light-rail median slab, footpaths, green-and-gold route board, and a solar wildlife-advisory beacon.",
            reference="Characteristic Canberra parliamentary approach. Public avenue only. No private address is stored.",
            route="urban-axis",
            tint=(0.42, 0.44, 0.42),
            seed=11101,
            lat=-35.28, lon=149.13, elev=571.0,
            hz=(90.0, 420.0),
            lanes=4, lane_w=3.3, median_w=6.2, shoulder_w=1.4,
            rail=True, sidewalk=True, batter="none", batter_h=0.0, bend=0.35, grade=0.0,
            gantry=False, guard="none", sign_w=2.8, mass=72000.0,
        )),
        _model(**_spec(
            slug="corridor-barton-highway-a25",
            title="Barton Highway A25",
            blurb="Rural two-lane public highway with a duplication-works concrete stub, gravel shoulders, and a rest-side swale.",
            reference="Public highway between the Federal Highway corridor and Yass. The model is the carriageway, not a town.",
            route="A25",
            tint=(0.40, 0.36, 0.30),
            seed=11102,
            lat=-35.07, lon=149.03, elev=600.0,
            hz=(80.0, 220.0),
            lanes=2, shoulder_w=2.0, bend=1.1, grade=0.08,
            stub_barrier=True, batter="both", batter_h=0.9, guard="R", rest="R",
            gravel=GRAVEL_OCHRE, mass=46000.0,
        )),
        _model(**_spec(
            slug="corridor-federal-highway-m23",
            title="Federal Highway M23",
            blurb="Divided public motorway with a concrete median, W-beam guardrail, and a Lake George escarpment batter.",
            reference="Public motorway past the Lake George escarpment. Already duplicated through this epoch.",
            route="M23",
            tint=(0.28, 0.30, 0.32),
            seed=11103,
            lat=-35.12, lon=149.37, elev=680.0,
            hz=(60.0, 140.0),
            lanes=4, lane_w=3.6, median_w=3.4, shoulder_w=2.4,
            barrier=True, gantry=True, guard="both", batter="L", batter_h=3.4, batter_w=2.4,
            batter_rgb=BASALT, bend=1.4, grade=0.25, sign_w=2.2, mass=110000.0,
            cut=3.2, batter_slope=0.7,
        )),
        _model(**_spec(
            slug="corridor-kings-highway-b52",
            title="Kings Highway B52",
            blurb="Clyde Mountain escarpment highway: climbing grade, rock cut batters, W-beam both sides, and a short gorge bridge.",
            reference="Public highway over the Clyde Mountain escarpment. Guardrail and curve improvements are public works.",
            route="B52",
            tint=(0.36, 0.32, 0.28),
            seed=11104,
            lat=-35.55, lon=149.95, elev=748.0,
            hz=(70.0, 180.0),
            lanes=2, lane_w=3.3, shoulder_w=1.1,
            bend=4.6, grade=1.35, barrier_line=True,
            batter="both", batter_h=3.8, batter_w=2.2, batter_rgb=ROCK,
            guard="both", bridge=True, gorge=14.0, cut=4.0, batter_slope=0.55,
            gauge_h=2.2, mass=64000.0,
        )),
        _model(**_spec(
            slug="corridor-monaro-highway-b23",
            title="Monaro Highway B23",
            blurb="Open tablelands public highway with wide gravel shoulders, a sealed rest turnout, and low fill batters.",
            reference="Public highway south from Canberra across the Monaro. Northern duplication is a separate epoch note, not a second model.",
            route="B23",
            tint=(0.46, 0.44, 0.40),
            seed=11105,
            lat=-35.72, lon=149.15, elev=812.0,
            hz=(75.0, 200.0),
            lanes=2, shoulder_w=2.6, bend=0.6, grade=0.12,
            batter="both", batter_h=0.55, batter_rgb=SOIL_COOL,
            rest="L", guard="none", gravel=GRAVEL_GREY, sign_w=2.6, mass=44000.0,
        )),
        _model(**_spec(
            slug="corridor-snowy-mountains-highway-b72",
            title="Snowy Mountains Highway B72",
            blurb="Talbingo alpine grade: rising carriageway, steep cut batters, both-side guardrail, flood gauge, and a culvert bridge.",
            reference="Public high-country highway. Seasonal snow is a terrain mask on the paired eco-intent terrain, not baked here.",
            route="B72",
            tint=(0.34, 0.38, 0.42),
            seed=11106,
            lat=-35.58, lon=148.30, elev=920.0,
            hz=(85.0, 260.0),
            lanes=2, lane_w=3.4, shoulder_w=1.15,
            bitumen=BITUMEN_COOL, bend=3.2, grade=1.7, barrier_line=True,
            batter="both", batter_h=4.2, batter_w=2.6, batter_rgb=BASALT,
            guard="both", bridge=True, gorge=16.0, cut=5.0, batter_slope=0.45,
            gauge_h=3.1, mass=70000.0,
        )),
        _model(**_spec(
            slug="corridor-hume-highway-m31",
            title="Hume Highway M31",
            blurb="Wide divided intercapital motorway with a concrete median barrier, overhead VMS gantry, and a sealed rest bay.",
            reference="Public intercapital motorway, fully duplicated through this epoch.",
            route="M31",
            tint=(0.20, 0.20, 0.22),
            seed=11107,
            lat=-35.02, lon=148.90, elev=540.0,
            hz=(50.0, 110.0),
            lanes=4, lane_w=3.7, median_w=4.2, shoulder_w=2.8,
            barrier=True, gantry=True, guard="both", rest="R",
            batter="both", batter_h=0.8, bend=0.5, grade=0.04,
            bitumen=BITUMEN, mass=140000.0, cut=0.8, batter_slope=2.0,
        )),
        _model(**_spec(
            slug="corridor-olympic-highway-a41",
            title="Olympic Highway A41",
            blurb="Inland two-lane public highway with a middle overtaking lane, gravel shoulders, and a small turnout.",
            reference="Public inland highway through the south-west slopes.",
            route="A41",
            tint=(0.42, 0.34, 0.26),
            seed=11108,
            lat=-35.12, lon=147.37, elev=220.0,
            hz=(78.0, 190.0),
            lanes=2, shoulder_w=1.8, overtake=True, bend=1.3, grade=0.1,
            batter="both", batter_h=0.6, gravel=GRAVEL_OCHRE, rest="R",
            guard="none", mass=42000.0,
        )),
        _model(**_spec(
            slug="corridor-sturt-highway-a20",
            title="Sturt Highway A20",
            blurb="Riverina public highway with a floodway sag, tall depth-gauge staff, ochre shoulders, and a low causeway profile.",
            reference="Public highway across the Riverina. Floodway gauges are road furniture.",
            route="A20",
            tint=(0.48, 0.34, 0.22),
            seed=11109,
            lat=-34.55, lon=146.40, elev=140.0,
            hz=(65.0, 160.0),
            lanes=2, shoulder_w=2.2, sag=0.22, formation_h=0.55, bend=0.4, grade=0.02,
            bitumen=BITUMEN_WARM, gravel=GRAVEL_OCHRE, batter="both", batter_h=0.35,
            batter_rgb=GRAVEL_OCHRE, gauge_h=3.4, guard="none", rest="L", mass=40000.0,
        )),
        _model(**_spec(
            slug="corridor-princes-highway-south-a1",
            title="Princes Highway south A1",
            blurb="South-coast public highway with a creek bridge, concrete duplication barrier, and a coastal shoulder wall.",
            reference="Public south-coast highway. Duplication and bypass works are carriageway furniture, not a second slug.",
            route="A1",
            tint=(0.32, 0.36, 0.38),
            seed=11110,
            lat=-35.91, lon=150.08, elev=18.0,
            hz=(70.0, 210.0),
            lanes=4, lane_w=3.5, median_w=2.2, shoulder_w=1.8,
            barrier=True, bridge=True, gorge=18.0, guard="L",
            batter="R", batter_h=1.6, batter_rgb=ROCK, bend=1.6, grade=0.15,
            cut=1.4, mass=98000.0,
        )),
        _model(**_spec(
            slug="corridor-maroondah-high-country-b300",
            title="Maroondah Highway B300",
            blurb="Victorian high-country public highway: a winding two-lane climb, tourist rest bay, and a large green-and-gold route board.",
            reference="Public tourist and freight highway into the Victorian high country.",
            route="B300",
            tint=(0.34, 0.36, 0.30),
            seed=11111,
            lat=-37.38, lon=145.62, elev=430.0,
            hz=(82.0, 230.0),
            lanes=2, lane_w=3.3, shoulder_w=1.3,
            bend=5.2, grade=0.95, barrier_line=True,
            batter="both", batter_h=2.4, batter_w=2.0, batter_rgb=SOIL_COOL,
            guard="R", rest="L", sign_w=3.4, gauge_h=2.0, mass=52000.0,
            cut=2.2, batter_slope=0.8,
        )),
        _model(**_spec(
            slug="corridor-great-ocean-road-b100",
            title="Great Ocean Road B100",
            blurb="Narrow cliff tourist road: limestone retaining wall, ocean-side concrete barrier, lookout turnout, and W-beam.",
            reference="Public scenic road cut into the cliff. No water surface is baked. The retaining wall is manufactured road structure.",
            route="B100",
            tint=(0.62, 0.58, 0.50),
            seed=11112,
            lat=-38.68, lon=143.39, elev=42.0,
            hz=(60.0, 150.0),
            lanes=2, lane_w=3.05, shoulder_w=0.7,
            bend=3.8, grade=0.45, barrier_line=True,
            cliff="R", cliff_h=8.4, cliff_rgb=LIMESTONE,
            batter="none", batter_h=0.0, guard="L", rest="L",
            sign_w=3.2, gauge_h=1.6, mass=58000.0,
            cut=6.0, batter_slope=0.35, gorge=0.0,
        )),
    ]


def n(value: float) -> str:
    text = f"{float(value):.4f}"
    if text == "-0.0000":
        return "0.0000"
    return text


def _beam_rings(geom) -> list:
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
    rings = []
    for i in range(3):
        t = i / 2.0
        cx = x0 + (x1 - x0) * t
        cy = y0 + (y1 - y0) * t
        cz = z0 + (z1 - z0) * t
        ring = []
        exp = 2.0 / 3.2
        for step in range(16):
            ang = 2.0 * math.pi * step / 16.0
            c = math.cos(ang)
            s = math.sin(ang)
            su = math.copysign(abs(c) ** exp, c)
            sb = math.copysign(abs(s) ** exp, s)
            ring.append(
                [
                    cx + su * hs * sx + sb * hu * bx,
                    cy + su * hs * sy + sb * hu * by,
                    cz + su * hs * sz + sb * hu * bz,
                ]
            )
        rings.append(ring)
    return rings


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def part_bounds(part) -> tuple[float, float, float, float, float, float]:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return (x0, x1, y0, y1, z0, z1)
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        radius = max(r0, r1)
        return (cx - radius, cx + radius, y0, y1, cz - radius, cz + radius)
    if kind == "beam":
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
    cx, cz, radius, half_w = geom
    return (cx - half_w, cx + half_w, 0.0, radius * 2.0, cz - radius, cz + radius)


def model_aabb(model: dict) -> tuple[list[float], list[float]]:
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 4) for v in mins], [round(v, 4) for v in maxs]


def _organic_prism(kind, geom):
    """20-point chamfered superellipse. Not a 4-vertex linear slab."""
    if kind == "wedge":
        x0, x1, y0, y1, z0, z1, shift = geom
    else:
        x0, x1, y0, y1, z0, z1 = geom
        shift = 0.0
    shrink_rate = abs(x1 - x0) * 0.46 if kind == "pediment" else 0.0
    rings = []
    exp = 2.0 / 3.6
    for index in range(3):
        t = index / 2.0
        y = y0 + (y1 - y0) * t
        cx = (x0 + x1) * 0.5 + shift * t
        cz = (z0 + z1) * 0.5
        rx = max(0.012, abs(x1 - x0) * 0.5 - shrink_rate * t)
        rz = max(0.012, abs(z1 - z0) * 0.5)
        ring = []
        for step in range(16):
            ang = 2.0 * math.pi * step / 16.0
            c = math.cos(ang)
            s = math.sin(ang)
            ring.append(
                [
                    cx + math.copysign(abs(c) ** exp, c) * rx,
                    y,
                    cz + math.copysign(abs(s) ** exp, s) * rz,
                ]
            )
        rings.append(ring)
    return rings


def _organic_cyl(geom):
    """20-point post. The base station is 20% wider so the collar roots into the slab."""
    cx, cz, y0, y1, r0, r1 = geom
    rings = []
    for index in range(3):
        t = index / 2.0
        y = y0 + (y1 - y0) * t
        radius = max(0.008, r0 + (r1 - r0) * t)
        if index == 0:
            radius *= 1.20
        ring = []
        for step in range(16):
            ang = 2.0 * math.pi * step / 16.0
            ring.append([cx + radius * math.cos(ang), y, cz + radius * math.sin(ang)])
        rings.append(ring)
    return rings


GRID_SPACING = 0.72
CONTACT_M = 0.010
STRETCH_M = 0.40
SPACING_FOR: dict[int, float] = {}


def _axis_samples(a: float, b: float, spacing: float) -> list[float]:
    if b < a:
        a, b = b, a
    span = b - a
    if span < 1e-6:
        b = a + 0.02
        span = 0.02
    steps = max(3, int(math.ceil(span / max(spacing, 0.05))))
    return [a + span * i / steps for i in range(steps + 1)]


def _put(axis_u: str, axis_v: str, axis_f: str, u: float, v: float, fixed: float) -> list[float]:
    point = {"x": 0.0, "y": 0.0, "z": 0.0}
    point[axis_u] = u
    point[axis_v] = v
    point[axis_f] = fixed
    return [point["x"], point["y"], point["z"]]


def _rect_ring(us: list[float], vs: list[float], axis_u: str, axis_v: str, axis_f: str, fixed: float) -> list:
    """Closed face loop. Sweeping it grids every side of the prism, not just 16 rim samples."""
    ring = []
    for u in us:
        ring.append(_put(axis_u, axis_v, axis_f, u, vs[0], fixed))
    for v in vs[1:]:
        ring.append(_put(axis_u, axis_v, axis_f, us[-1], v, fixed))
    for u in us[-2::-1]:
        ring.append(_put(axis_u, axis_v, axis_f, u, vs[-1], fixed))
    for v in vs[-2:0:-1]:
        ring.append(_put(axis_u, axis_v, axis_f, us[0], v, fixed))
    return ring


def grid_box_sections(geom, spacing: float) -> list:
    x0, x1, y0, y1, z0, z1 = geom
    if x1 < x0:
        x0, x1 = x1, x0
    if y1 < y0:
        y0, y1 = y1, y0
    if z1 < z0:
        z0, z1 = z1, z0
    dx, dy, dz = max(x1 - x0, 0.02), max(y1 - y0, 0.02), max(z1 - z0, 0.02)
    x1, y1, z1 = x0 + dx, y0 + dy, z0 + dz
    if dx >= dy and dx >= dz:
        stations = _axis_samples(x0, x1, spacing)
        return [_rect_ring(_axis_samples(y0, y1, spacing), _axis_samples(z0, z1, spacing), "y", "z", "x", s) for s in stations]
    if dz >= dy:
        stations = _axis_samples(z0, z1, spacing)
        return [_rect_ring(_axis_samples(x0, x1, spacing), _axis_samples(y0, y1, spacing), "x", "y", "z", s) for s in stations]
    stations = _axis_samples(y0, y1, spacing)
    return [_rect_ring(_axis_samples(x0, x1, spacing), _axis_samples(z0, z1, spacing), "x", "z", "y", s) for s in stations]


def _bounds_of(part) -> tuple[float, float, float, float, float, float]:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return (min(x0, x1), max(x0, x1), min(y0, y1), max(y0, y1), min(z0, z1), max(z0, z1))
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        radius = max(abs(r0), abs(r1), 0.02)
        lo, hi = (y0, y1) if y0 <= y1 else (y1, y0)
        return (cx - radius, cx + radius, lo, hi, cz - radius, cz + radius)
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


def _aabb_gap(a, b) -> float:
    dx = max(0.0, a[0] - b[1], b[0] - a[1])
    dy = max(0.0, a[2] - b[3], b[2] - a[3])
    dz = max(0.0, a[4] - b[5], b[4] - a[5])
    return math.sqrt(dx * dx + dy * dy + dz * dz)


def _extend_span(a0: float, a1: float, b0: float, b1: float) -> tuple[float, float]:
    if a1 < a0:
        a0, a1 = a1, a0
    if b1 < b0:
        b0, b1 = b1, b0
    if a0 > b1 and (a0 - b1) <= STRETCH_M:
        a0 = b1 - CONTACT_M
    elif a1 < b0 and (b0 - a1) <= STRETCH_M:
        a1 = b0 + CONTACT_M
    return a0, a1


def _stretch_box(geom, pb) -> tuple:
    x0, x1, y0, y1, z0, z1 = geom
    x0, x1 = _extend_span(x0, x1, pb[0], pb[1])
    y0, y1 = _extend_span(y0, y1, pb[2], pb[3])
    z0, z1 = _extend_span(z0, z1, pb[4], pb[5])
    if y0 < 0.0:
        y0 = 0.0
    if y1 < y0 + 0.02:
        y1 = y0 + 0.02
    return (x0, x1, y0, y1, z0, z1)


def _stretch_cyl(geom, pb) -> tuple:
    cx, cz, y0, y1, r0, r1 = geom
    if y1 < y0:
        y0, y1 = y1, y0
    if y0 > pb[3] and (y0 - pb[3]) <= STRETCH_M:
        y0 = max(0.0, pb[3] - CONTACT_M)
    return (cx, cz, y0, y1, r0, r1)


def _bridge_box(cb, pb) -> tuple:
    def axis_span(c0, c1, p0, p1):
        if c1 < c0:
            c0, c1 = c1, c0
        if p1 < p0:
            p0, p1 = p1, p0
        if c0 > p1:
            return p1 - CONTACT_M, c0 + CONTACT_M
        if c1 < p0:
            return c1 - CONTACT_M, p0 + CONTACT_M
        lo, hi = max(c0, p0), min(c1, p1)
        if hi - lo < 0.06:
            if p0 - 0.02 <= c0 and c1 <= p1 + 0.02:
                lo, hi = c0, max(c1, c0 + 0.06)
            else:
                mid = (lo + hi) * 0.5 if hi >= lo else (c0 + c1) * 0.5
                lo, hi = mid - 0.04, mid + 0.04
        return lo, hi

    x0, x1 = axis_span(cb[0], cb[1], pb[0], pb[1])
    y0, y1 = axis_span(cb[2], cb[3], pb[2], pb[3])
    z0, z1 = axis_span(cb[4], cb[5], pb[4], pb[5])
    if y0 < 0.0:
        y0 = 0.0
    if y1 < y0 + 0.03:
        y1 = y0 + 0.03
    if x1 < x0 + 0.04:
        x1 = x0 + 0.04
    if z1 < z0 + 0.04:
        z1 = z0 + 0.04
    return (x0, x1, y0, y1, z0, z1)


def _with_geom(part, geom):
    return (part[0], part[1], part[2], geom, part[4], part[5], part[6], part[7])


def _with_parent(part, parent):
    return (part[0], parent, part[2], part[3], part[4], part[5], part[6], part[7])


def _expand_root(parts: list) -> list:
    roots = [part for part in parts if part[1] is None]
    if not roots:
        raise RuntimeError("corridor assembly has no root roadbed")
    root = max(roots, key=lambda part: (_bounds_of(part)[1] - _bounds_of(part)[0]) * (_bounds_of(part)[5] - _bounds_of(part)[4]))
    xs, zs = [], []
    for part in parts:
        box = _bounds_of(part)
        xs.extend((box[0], box[1]))
        zs.extend((box[4], box[5]))
    rb = _bounds_of(root)
    if root[2] != "box":
        return parts
    geom = (
        min(min(xs) - 0.05, rb[0]),
        max(max(xs) + 0.05, rb[1]),
        0.0,
        max(rb[3], 0.10),
        min(min(zs) - 0.05, rb[4]),
        max(max(zs) + 0.05, rb[5]),
    )
    out = []
    for part in parts:
        if part[0] == root[0]:
            out.append(_with_geom(part, geom))
        elif part[1] is None:
            out.append(_with_parent(part, root[0]))
        else:
            out.append(part)
    return out


def _topo(parts: list) -> list:
    by = {part[0]: part for part in parts}
    ordered, seen = [], set()

    def walk(key):
        if key in seen or key not in by:
            return
        seen.add(key)
        parent = by[key][1]
        if parent:
            walk(parent)
        ordered.append(by[key])

    for part in parts:
        walk(part[0])
    return ordered


def _assert_contacts(parts: list) -> None:
    import verify_pass3_polish as vp

    clouds = {}
    for part in parts:
        pts = [(float(p[0]), float(p[1]), float(p[2])) for ring in sections_for(part) for p in ring]
        if not pts:
            raise RuntimeError(f"{part[0]} produced an empty loft")
        clouds[part[0]] = pts
    root_pts = [p for part in parts if part[1] is None for p in clouds[part[0]]]
    extent = vp.axis_span(root_pts) if root_pts else 1.0
    limit = max(vp.CONTIGUITY_M, vp.EXTENT_FRACTION * extent)
    fails = []
    grids = {}
    known = set(clouds)
    for part in parts:
        parent = part[1]
        if not parent:
            continue
        if parent not in known:
            fails.append(f"{part[0]} parent {parent} is missing")
            continue
        grid = grids.get(parent)
        if grid is None:
            grid = vp.VertexGrid(clouds[parent], limit)
            grids[parent] = grid
        dist = vp.separation(clouds[part[0]], clouds[parent], grid, limit)
        gap = _aabb_gap(_bounds_of(part), _bounds_of(next(item for item in parts if item[0] == parent)))
        if dist > limit or gap > CONTACT_M + 1e-4:
            fails.append(f"{part[0]} dist {dist:.3f} gap {gap:.3f} parent {parent} limit {limit:.3f}")
    if fails:
        raise RuntimeError(f"{len(fails)} contact failures: " + "; ".join(fails[:10]))


def seal_corridor_contacts(parts: list) -> list:
    """Full-footprint roadbed, face grids, and <=10mm sockets or contact bonds."""
    global GRID_SPACING
    parts = _expand_root(list(parts))
    root = next(part for part in parts if part[1] is None)
    box = _bounds_of(root)
    extent = max(box[1] - box[0], box[3] - box[2], box[5] - box[4], 1.0)
    limit = max(0.015, 0.03 * extent)
    GRID_SPACING = min(0.90, max(0.22, limit * 0.55 * math.sqrt(2.0)))
    live = {part[0]: part for part in parts}
    bonds = []
    for part in _topo(parts):
        part = live[part[0]]
        if not part[1]:
            continue
        parent = live[part[1]]
        pb = _bounds_of(parent)
        if part[2] == "box":
            part = _with_geom(part, _stretch_box(part[3], pb))
        elif part[2] == "cyl":
            part = _with_geom(part, _stretch_cyl(part[3], pb))
        if _aabb_gap(_bounds_of(part), pb) <= CONTACT_M + 1e-6:
            live[part[0]] = part
            continue
        key = f"bond_{part[0]}"
        serial = 2
        while key in live:
            key = f"bond_{part[0]}_{serial}"
            serial += 1
        bond = (key, parent[0], "box", _bridge_box(_bounds_of(part), pb), parent[4], 0.74, 0.06, parent[7])
        part = _with_parent(part, key)
        live[part[0]] = part
        live[key] = bond
        bonds.append(bond)
    result = [live[part[0]] for part in parts]
    result.extend(bonds)
    SPACING_FOR[id(result)] = GRID_SPACING
    _assert_contacts(result)
    return result


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        return grid_box_sections(geom, GRID_SPACING)
    if kind in ("wedge", "pediment"):
        return _organic_prism(kind, geom)
    if kind == "cyl":
        return _organic_cyl(geom)
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        span = min(abs(x1 - x0), abs(y1 - y0), abs(z1 - z0))
        bevel = 0.0 if span < 0.25 else min(0.08, span * 0.12)
        rings = []
        for i in range(3):
            y = y0 + (y1 - y0) * (i / 2.0)
            if bevel <= 0:
                rings.append([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]])
            else:
                rings.append(
                    [
                        [x0 + bevel, y, z0],
                        [x1 - bevel, y, z0],
                        [x1, y, z0 + bevel],
                        [x1, y, z1 - bevel],
                        [x1 - bevel, y, z1],
                        [x0 + bevel, y, z1],
                        [x0, y, z1 - bevel],
                        [x0, y, z0 + bevel],
                    ]
                )
        return rings
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        rings = []
        count = 8
        for i in range(3):
            t = i / 2.0
            y = y0 + (y1 - y0) * t
            radius = r0 + (r1 - r0) * t
            ring = []
            for k in range(count):
                angle = 2.0 * math.pi * k / count
                ring.append([cx + radius * math.cos(angle), y, cz + radius * math.sin(angle)])
            rings.append(ring)
        return rings
    if kind == "beam":
        return _beam_rings(geom)
    raise ValueError(kind)


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-11 made-world carriageway. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh and no natural biome terrain. Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        "",
        'let carved = capability.invoke("qualia.openworld.carve_spline_roads_rivers_bridges_tunnels", {',
        f"    corridor_length_m: {n(model['length_m'])}, road_width_m: {n(model['road_w'])},",
        f"    mean_cut_depth_m: {n(model['cut'])}, batter_slope: {n(model['batter_slope'])}, gorge_span_m: {n(model['gorge'])}",
        "});",
        'let geo_alignment = capability.invoke("hypermedia.locus.transcode_geospatial_vector", {',
        f"    lon: {n(model['lon'])}, lat: {n(model['lat'])}, zoom: 11",
        "});",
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
        key, parent, _kind, _geom, rgb, rough, metal, semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:m_{key},semantic_id:"made:{semantic}#{key}",'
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
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.006,",
        "    bands: [4, 1], band_strength: 0.32, roughness: 0.55, metallic: 0.0400",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.58, metallic: 0.0400, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"swing_twist_rad:[0.0500,0.0500,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:240"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f'source: pbr_base, joints: [{",".join(joint_bits)}]}});'
    )
    bind_bits = []
    for index, joint in enumerate(model["joints"]):
        name = joint[0]
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[0.0,{n(0.4 + index * 0.35)},0.0],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.5, width * 0.15))}, actor_group_iri: "{entity}#datum", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    for morph_index, morph in enumerate(model["morphs"]):
        delta = 0.008 if morph_index == 0 else 0.012
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0,{n(delta * 0.4)},0.006]}}]"
            "}"
        )
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.5, width * 0.15))}, actor_group_iri: "{entity}#datum", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_dry = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 0.98)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.004, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_wet = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 1.02)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.006, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    for trigger in model["triggers"]:
        anchor = "beacon_arm" if "wildlife" in trigger else "datum"
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://qualia.poiesis.org/ontology#CorridorTrigger",'
            f'topic_iri:"https://qualia.poiesis.org/topic/{trigger}",category:"physical"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [{n(length * 0.8)}, {n(length * 1.2)}],",
        f"        width_m: [{n(width * 0.8)}, {n(width * 1.2)}],",
        f"        height_m: [{n(height * 0.5)}, {n(height * 1.3)}],",
        f"        mass_kg: [{n(model['mass'] * 0.7)}, {n(model['mass'] * 1.4)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_dry.mesh, mass_kg: {n(model['mass'] * 0.98)} }},",
        f"        {{ mesh: pheno_wet.mesh, mass_kg: {n(model['mass'] * 1.02)} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 },",
        "        { age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
        "    ]",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#carriageway_lane_gravel_shoulder_drainage_swale_cut_fill_batter_bridge_deck_rest_turnout_bay",',
        '        role: "SemanticOverlay",',
        '        morphology: "DirectedMultigraph",',
        "        anchors: [",
        '            { domain: "Vertex", cell_index: 0 },',
        '            { domain: "Vertex", cell_index: 1 },',
        '            { domain: "Vertex", cell_index: 2 },',
        '            { domain: "Vertex", cell_index: 3 },',
        '            { domain: "Vertex", cell_index: 4 },',
        '            { domain: "Vertex", cell_index: 5 }',
        "        ],",
        "        edges: []",
        "    }]",
        "});",
    ]
    strips = []
    for index, clip in enumerate(model["clips"]):
        strips.append(
            "{"
            f'name:"{clip}",start_time:{n(index * 0.2)},end_time:{n(1.4 + index * 0.15)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.12 + index * 0.04)},0.0],transition:\"sine\""
            "}"
        )
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        '        { id: "datum", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.6, inv_mass: 0.0 },',
        '        { id: "beacon_arm", position: [2.0, 3.4, 8.0], velocity: [0.0, 0.0, 0.02], radius: 0.25, inv_mass: 0.08 }',
        "    ],",
        "    area_override: { bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 20.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [1.2, 0.0, 0.3] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.7",
        "});",
        'let kf_beacon = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.5, value: [0.0, 0.35, 0.0] },",
        "        { time: 1.2, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_gauge = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 0.2, 0.0], target: [0.2, 1.6, 0.4], pole: [0.4, 1.2, 0.0], upper_length: 0.8, lower_length: 0.7",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.02, 0.0], curr_rotation: [0.0, 0.0872, 0.0, 0.9962], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: 0.12 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 420, max_error: 0.28 });',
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
        'let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        "    strokes: [",
        '        { op: "raise", x: 8.0, y: 8.0, radius: 3.0, strength: 0.04, falloff: "gaussian" },',
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.25, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-6.0, 0.0, -6.0], voxel_size: 2.0, grid_dims: [4, 4, 4], epoch_s: 1554076800.0,",
        "    sources: [{ position: [1.5, 3.2, 8.0], e_amplitude: [4.0, 2.2, 0.4], wavelength_nm: 590.0, phase: 0.0, stokes: [0.12, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 3.4, 8.0], dipole_moment: [0.02, 0.04, 0.01], carrier_hz: 433000000.0, potential_v: 12.0, label: "wildlife_beacon_bus" }],',
        f'    constitutive: {{ epsilon_r: 4.8, mu_r: 1.0, conductivity_s_per_m: 0.01, model: "made_world_carriageway", label: "{slug} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.2 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.16 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1800, amplitude: 0.08 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 700.0, q: 0.7, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.04 },",
        "        { audio: tone_high, gain: 0.25, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.02 }",
        "    ],",
        "    master_gain: 0.55",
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
        "    { key: \"lods/lod0.10d\", resource: skinned.container_10d },",
        "    { key: \"lods/lod1.10d\", resource: lod1_10d },",
        "    { key: \"lods/lod2.10d\", resource: lod2_10d },",
        "    { key: \"lods/impostor.10d\", resource: impostor.asset },",
        f'    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{slug}-material.m64", resource: material_m64 }},',
        f'    {{ key: "{slug}-field.emf", resource: field_emf }},',
        f'    {{ key: "{slug}-cue.qac", resource: cue_qac }},',
        "    { key: \"actuation.vbc\", resource: vbc },",
        "    { key: \"surface-albedo.png\", resource: surface_pbr_set.colour },",
        "    { key: \"surface-normal.png\", resource: surface_pbr_set.normal },",
        "    { key: \"surface-orm.png\", resource: surface_pbr_set.orm },",
        "    { key: \"spectral-slice.png\", resource: spectral_slice_png },",
        "    { key: \"turnaround.png\", resource: assembly.turntable_png },",
        "    { key: \"blueprint.svg\", resource: assembly.blueprint_svg }",
        "] };",
        "",
    ]
    return "\n".join(lines) + "\n"


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    triggers = " ".join(model["triggers"])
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
        domain: "made_world",
        route: "{model["route"]}",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "carriageway_open",
        epoch_year: clamp(epoch_year, {float(model["epoch_from"])}, {float(model["epoch_to"])}),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wetness_01: f64) {{
    let two_pi = 6.283185307179586;
    let beacon = 0.5 + 0.5 * math.sin(two_pi * 0.5 * time_s);
    return {{
        beacon_flash: beacon,
        wet_bitumen: clamp(wetness_01, 0.0, 1.0),
        advisory_speed_m_s: clamp(speed_ms, 0.0, 36.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let in_bay = if distance_m < 22.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        rest_bay_proximity: in_bay,
        named_triggers: "{triggers}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, daylight_01: f64) {{
    let night = 1.0 - clamp(daylight_01, 0.0, 1.0);
    return {{
        macro_id: macro_id,
        wildlife_beacon_emissive: night,
        vms_cycle: night,
        epoch_blend: clamp(daylight_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(wetness_01: f64, traffic: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "prop_structure",
        route: "{model["route"]}",
        wetness_01: clamp(wetness_01, 0.0, 1.0),
        traffic_count: traffic,
        summary: "{slug} public carriageway grounded at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, {float(model["epoch_from"])});
let sample_tick = on_tick(16.0, 1.0, 0.35);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.25);
let sample_summary = summarize_observation(0.35, 6.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    title = model["title"]
    socket_names = (
        "socket_carriageway_lane",
        "socket_gravel_shoulder",
        "socket_drainage_swale",
        "socket_cut_fill_batter",
        "socket_bridge_deck",
        "socket_rest_turnout_bay",
        "socket_wildlife_beacon",
        "socket_planting_aref",
    )
    sockets = "\n".join(f"    poiesis:hasSocket <{entity}#{name}> ;" for name in socket_names)
    index = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a poiesis:EngineeredArtefact ;
    dct:title "{title}" ;
    poiesis:primaryArtefact <{entity}#artefact> .
"""
    artefact = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a poiesis:PublicCarriageway ;
    dct:title "{title}" ;
    poiesis:routeCode "{model["route"]}" ;
    poiesis:hasPlantingSocket <{entity}#socket-planting-aref> ;
    poiesis:hasStockingSocket <{entity}#socket-stocking-aref> ;
{sockets}
    poiesis:curbMassKg "{model["mass"]}"^^xsd:decimal ;
    poiesis:groundContact "formation_toe_y_0" ;
    poiesis:epochFrom {model["epoch_from"]} ;
    poiesis:epochTo {model["epoch_to"]} .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#CarriagewayShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path poiesis:hasPlantingSocket ; sh:minCount 1 ] ;
    sh:property [ sh:path poiesis:hasStockingSocket ; sh:minCount 1 ] ;
    sh:property [ sh:path poiesis:curbMassKg ; sh:minCount 1 ; sh:datatype xsd:decimal ] .
"""
    return {
        "index.n3": index,
        "artefact.n3": artefact,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "made_world", title),
    }


def emit_plenum(model: dict) -> dict:
    slug = model["slug"]
    plenum = scaffold.render_plenum_manifest(
        slug, "made_world", "prop_structure", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 3)
    plenum["physics_matter"]["dynamics"]["body_type"] = "kinematic_articulated"
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.6, "looping": True, "stride_m": 0.0}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["kinematics_animation"]["ik_targets"] = [
        {"id": "ik_flood_gauge", "mode": "gauge_staff"},
        {"id": "ik_beacon_arm", "mode": "hinge"},
    ]
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 24.0, "kind": "corridor_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:CarriagewayLane", "id": "socket_carriageway_lane", "max_concurrent": 4},
        {"affordance_iri": "poiesis:GravelShoulder", "id": "socket_gravel_shoulder", "max_concurrent": 2},
        {"affordance_iri": "poiesis:DrainageSwale", "id": "socket_drainage_swale", "max_concurrent": 2},
        {"affordance_iri": "poiesis:CutFillBatter", "id": "socket_cut_fill_batter", "max_concurrent": 2},
        {"affordance_iri": "poiesis:BridgeDeck", "id": "socket_bridge_deck", "max_concurrent": 1},
        {"affordance_iri": "poiesis:RestTurnoutBay", "id": "socket_rest_turnout_bay", "max_concurrent": 3},
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "max_concurrent": 4},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 2},
    ]
    plenum["persistence_provenance"]["historical_epoch_clock"] = {
        "valid_from_year": model["epoch_from"],
        "valid_to_year": model["epoch_to"],
    }
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone made-world carriageway (`{model["slug"]}`), one directory, one public highway segment.

{model["blurb"]}

{model["reference"]}

Route code `{model["route"]}`. Characteristic segment about 36 m long, not a survey centreline and not a bundle of other highways. Basal formation contact is y = 0.0 m, +Y up, +Z forward. Manufactured pavement, furniture, and retaining structure only. Roadside organisms are `poiesis:hasPlantingSocket` and `poiesis:hasStockingSocket` references.

Articulated furniture: solar wildlife-advisory beacon arm, VMS panel, flood-gauge staff, and route-sign face. Morphs: WetBitumenRainSheen and BeaconLampEmissive. Triggers: waypoint enter, rest-bay pullover, dusk wildlife advisory, and epoch roadworks.

Custodianship stays with natural persons and public road stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    text = scaffold.render_manifest_yaml(model["slug"], "made_world", model["title"])
    return text.replace("fiction: false", "fiction: true", 1)


def write_sources(model: dict) -> Path:
    slug = model["slug"]
    root = POIESIS / slug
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
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(emit_manifest(model), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(model), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "made_world",
        "work_packet": PACKET,
        "entity_iri": f"https://qualia.poiesis.org/entities/{slug}",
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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-4000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1500:])


def install_export(model: dict, export_dir: Path, hmc_path: Path) -> None:
    slug = model["slug"]
    dist = POIESIS / slug / "dist"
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
    root = POIESIS / slug
    for source_name, out_name in (("index.n3", "index.q42"), ("artefact.n3", "artefact.q42")):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def preview_model(model: dict, run_dir: Path) -> None:
    slug = model["slug"]
    root = POIESIS / slug
    asset = root / "dist" / f"{slug}.10d"
    out = run_dir / "preview"
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=240)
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
    studio = previews / "three-quarter-view-assumed.png"
    if studio.is_file():
        shutil.copy2(studio, previews / "turnaround.png")
    receipt = previews / "review-receipt.json"
    if receipt.is_file():
        doc = json.loads(receipt.read_text(encoding="utf-8"))
        doc["work_packet"] = PACKET
        doc["slug"] = slug
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw11-{slug}-{stamp}"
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
        timeout=600,
    )
    install_export(model, export_dir, hmc)
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-11 southern highway corridor repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in corridor_models() if not selected or model["slug"] in selected]
    if len(models) != (len(selected) or 12):
        print("unknown slug in --only")
        return 1
    failures = []
    for model in models:
        print(f"== {model['slug']} parts={len(model['parts'])}", flush=True)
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
