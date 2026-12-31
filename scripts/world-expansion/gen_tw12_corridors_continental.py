#!/usr/bin/env python3
"""TW-12: ten standalone northern, inland, and trans-continental highway corridors.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured corridor per directory under C:\\github\\poiesis. DOM-AX-1:
road furniture only, with poiesis planting and stocking sockets. No baked
organisms and no natural biome mesh. Scratch produce/preview stays under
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

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")
PACKET = "TW-12"

BITUMEN = (0.11, 0.11, 0.12)
WHITE = (0.94, 0.94, 0.91)
GOLD = (0.86, 0.66, 0.14)
GREEN = (0.08, 0.36, 0.20)
RED = (0.70, 0.09, 0.08)
GALV = (0.76, 0.78, 0.80)
CONCRETE = (0.72, 0.72, 0.70)
AMBER = (0.93, 0.55, 0.08)
TIMBER = (0.42, 0.26, 0.14)

TRIGGERS = [
    "trigger_corridor_waypoint_enter",
    "trigger_rest_bay_pullover",
    "trigger_wildlife_dusk_advisory",
    "trigger_epoch_roadworks_or_upgrade",
]
CLIPS = ["beacon_yaw_dusk_advisory", "flood_gauge_rise", "vms_panel_hinge", "wet_sheen_settle"]
MORPHS = ["WetBitumenRainSheen", "BeaconLampPulse"]


def _model(**kwargs):
    return kwargs


def span(a: float, b: float, minimum: float = 0.02) -> tuple[float, float]:
    lo, hi = (a, b) if a <= b else (b, a)
    if hi - lo < minimum:
        hi = lo + minimum
    return lo, hi


def add_box(parts, key, parent, geom, rgb, rough, metal, semantic):
    x0, x1, y0, y1, z0, z1 = geom
    parts.append(
        (
            key,
            parent,
            "box",
            (*span(x0, x1), *span(y0, y1), *span(z0, z1)),
            rgb,
            rough,
            metal,
            semantic,
        )
    )


def add_cyl(parts, key, parent, cx, cz, y0, y1, radius, rgb, rough, metal, semantic):
    parts.append((key, parent, "cyl", (cx, cz, y0, max(y1, y0 + 0.05), radius, radius), rgb, rough, metal, semantic))


def add_beam(parts, key, parent, geom, rgb, rough, metal, semantic):
    parts.append((key, parent, "beam", geom, rgb, rough, metal, semantic))


def add_carriageway(parts, prefix, x0, x1, y, z0, z1, parent, bitumen=BITUMEN, dashed=True, verge=True):
    """Crowned seal plus white edge lines and a broken centre line. y is the formation top."""
    xa, xb = span(x0, x1, 0.4)
    za, zb = span(z0, z1, 0.4)
    mid = (xa + xb) * 0.5
    crown = min(0.55, (xb - xa) * 0.12)
    add_box(parts, f"{prefix}_lane_l", parent, (xa, mid - 0.05, y, y + 0.07, za, zb), bitumen, 0.55, 0.02, "CarriagewayLane")
    add_box(parts, f"{prefix}_crown", parent, (mid - crown, mid + crown, y + 0.02, y + 0.11, za, zb), bitumen, 0.48, 0.03, "CarriagewayLane")
    add_box(parts, f"{prefix}_lane_r", parent, (mid + 0.05, xb, y, y + 0.07, za, zb), bitumen, 0.55, 0.02, "CarriagewayLane")
    add_box(parts, f"{prefix}_edge_l", parent, (xa, xa + 0.12, y + 0.10, y + 0.14, za, zb), WHITE, 0.35, 0.04, "EdgeLine")
    add_box(parts, f"{prefix}_edge_r", parent, (xb - 0.12, xb, y + 0.10, y + 0.14, za, zb), WHITE, 0.35, 0.04, "EdgeLine")
    if verge:
        add_box(parts, f"{prefix}_verge_l", parent, (xa - 2.6, xa - 0.35, y, y + 0.09, za, zb), (0.08, 0.48, 0.18), 0.7, 0.02, "GravelShoulder")
        add_box(parts, f"{prefix}_verge_r", parent, (xb + 0.35, xb + 2.6, y, y + 0.09, za, zb), (0.10, 0.32, 0.68), 0.55, 0.04, "GravelShoulder")
    if not dashed:
        return
    length = zb - za
    step = max(1.6, length / 6.0)
    cursor = za + 0.4
    index = 0
    while cursor + 0.7 < zb and index < 8:
        add_box(
            parts,
            f"{prefix}_dash_{index}",
            parent,
            (mid - 0.06, mid + 0.06, y + 0.11, y + 0.145, cursor, cursor + 0.7),
            WHITE,
            0.32,
            0.05,
            "CentreLine",
        )
        cursor += step
        index += 1


def add_shoulders(parts, prefix, x_inner_l, x_outer_l, x_inner_r, x_outer_r, y, z0, z1, parent, color):
    add_box(parts, f"{prefix}_shoulder_l", parent, (x_outer_l, x_inner_l, y, y + 0.05, z0, z1), color, 0.86, 0.02, "GravelShoulder")
    add_box(parts, f"{prefix}_shoulder_r", parent, (x_inner_r, x_outer_r, y, y + 0.05, z0, z1), color, 0.86, 0.02, "GravelShoulder")


def add_swales(parts, prefix, x_l, x_r, z0, z1, parent, color):
    add_box(parts, f"{prefix}_swale_l", parent, (x_l - 0.7, x_l, 0.0, 0.06, z0, z1), color, 0.9, 0.01, "DrainageSwale")
    add_box(parts, f"{prefix}_swale_r", parent, (x_r, x_r + 0.7, 0.0, 0.06, z0, z1), color, 0.9, 0.01, "DrainageSwale")


def add_batters(parts, prefix, x_l0, x_l1, x_r0, x_r1, height, z0, z1, parent, color):
    add_box(parts, f"{prefix}_batter_l", parent, (x_l0, x_l1, 0.0, height, z0, z1), color, 0.88, 0.02, "CutFillBatter")
    add_box(parts, f"{prefix}_batter_r", parent, (x_r0, x_r1, 0.0, height * 0.86, z0, z1), color, 0.88, 0.02, "CutFillBatter")


def add_guardrail(parts, prefix, x, y, z0, z1, parent):
    add_box(parts, f"{prefix}_rail_a", parent, (x - 0.08, x + 0.08, y + 0.48, y + 0.62, z0, z1), GALV, 0.32, 0.72, "Guardrail")
    add_box(parts, f"{prefix}_rail_b", parent, (x - 0.06, x + 0.06, y + 0.28, y + 0.38, z0, z1), GALV, 0.34, 0.7, "Guardrail")
    length = abs(z1 - z0)
    count = max(2, int(length / 4.0))
    for index in range(count):
        z = z0 + (z1 - z0) * (index + 0.5) / count
        add_box(
            parts,
            f"{prefix}_post_{index}",
            parent,
            (x - 0.05, x + 0.05, y, y + 0.55, z - 0.05, z + 0.05),
            GALV,
            0.4,
            0.6,
            "Guardrail",
        )


def add_guideposts(parts, prefix, x, z0, z1, parent, count=5):
    for index in range(count):
        z = z0 + (z1 - z0) * (index + 0.5) / count
        add_cyl(parts, f"{prefix}_post_{index}", parent, x, z, 0.0, 0.95, 0.045, WHITE, 0.4, 0.08, "Guidepost")
        add_box(
            parts,
            f"{prefix}_cap_{index}",
            f"{prefix}_post_{index}",
            (x - 0.05, x + 0.05, 0.9, 1.05, z - 0.05, z + 0.05),
            RED,
            0.35,
            0.15,
            "Guidepost",
        )


def add_furniture(parts, y, beacon, gauge, vms, sign, planters, parent):
    bx, bz = beacon
    add_box(parts, "beacon_mast", parent, (bx - 0.07, bx + 0.07, y, y + 3.05, bz - 0.07, bz + 0.07), GALV, 0.38, 0.62, "WildlifeBeacon")
    add_box(parts, "beacon_head", "beacon_mast", (bx - 0.28, bx + 0.28, y + 2.72, y + 2.98, bz - 0.12, bz + 0.16), AMBER, 0.28, 0.4, "WildlifeBeacon")
    add_box(parts, "beacon_solar", "beacon_head", (bx - 0.26, bx + 0.26, y + 2.98, y + 3.08, bz - 0.18, bz + 0.18), (0.10, 0.14, 0.18), 0.22, 0.55, "WildlifeBeacon")
    gx, gz = gauge
    add_box(parts, "flood_gauge_staff", parent, (gx - 0.05, gx + 0.05, y, y + 1.85, gz - 0.05, gz + 0.05), WHITE, 0.4, 0.06, "FloodGauge")
    for index, gy in enumerate((0.35, 0.7, 1.05, 1.4)):
        band = RED if index % 2 == 0 else (0.08, 0.08, 0.08)
        add_box(
            parts,
            f"flood_band_{index}",
            "flood_gauge_staff",
            (gx - 0.07, gx + 0.07, y + gy, y + gy + 0.12, gz - 0.06, gz + 0.06),
            band,
            0.4,
            0.08,
            "FloodGauge",
        )
    add_box(parts, "flood_gauge_slider", "flood_gauge_staff", (gx - 0.1, gx + 0.1, y + 0.55, y + 0.7, gz - 0.08, gz + 0.08), AMBER, 0.3, 0.2, "FloodGauge")
    vx, vz = vms
    add_box(parts, "vms_post", parent, (vx - 0.08, vx + 0.08, y, y + 2.35, vz - 0.08, vz + 0.08), GALV, 0.36, 0.6, "VmsSign")
    add_box(parts, "vms_panel", "vms_post", (vx - 0.08, vx + 0.9, y + 1.7, y + 2.45, vz - 0.04, vz + 0.06), (0.10, 0.12, 0.13), 0.3, 0.2, "VmsSign")
    add_box(parts, "vms_lamp", "vms_panel", (vx + 0.05, vx + 0.75, y + 1.85, y + 2.3, vz + 0.05, vz + 0.09), AMBER, 0.25, 0.35, "VmsSign")
    sx, sz = sign
    add_box(parts, "route_post", parent, (sx - 0.06, sx + 0.06, y, y + 2.15, sz - 0.06, sz + 0.06), GALV, 0.4, 0.5, "RouteSign")
    add_box(parts, "route_board", "route_post", (sx - 0.15, sx + 0.95, y + 1.35, y + 2.2, sz - 0.04, sz + 0.05), GREEN, 0.4, 0.12, "RouteSign")
    add_box(parts, "route_shield", "route_board", (sx + 0.15, sx + 0.62, y + 1.55, y + 2.02, sz + 0.04, sz + 0.08), GOLD, 0.35, 0.28, "RouteSign")
    for index, (px, pz) in enumerate(planters):
        add_box(parts, f"planter_socket_{index}", parent, (px, px + 0.55, y, y + 0.42, pz, pz + 0.55), TIMBER, 0.7, 0.04, "PlanterSocket")


def add_turnout(parts, key, x0, x1, z0, z1, y, parent, color):
    add_box(parts, key, parent, (x0, x1, y, y + 0.06, z0, z1), color, 0.84, 0.02, "RestTurnoutBay")


def add_culvert(parts, key, x0, x1, z0, z1, parent):
    add_box(parts, key, parent, (x0, x1, 0.0, 0.22, z0, z1), CONCRETE, 0.7, 0.08, "BridgeDeck")


def newell_parts():
    parts = []
    red = (0.58, 0.24, 0.12)
    red_deep = (0.46, 0.16, 0.08)
    add_box(parts, "formation", None, (-10.5, 11.2, 0.0, 0.08, -18.0, 18.0), red_deep, 0.9, 0.02, "Formation")
    add_batters(parts, "plain", -10.2, -5.4, 5.6, 10.8, 0.72, -18.0, 18.0, "formation", red)
    add_shoulders(parts, "plain", -5.4, -4.3, 4.3, 6.4, 0.08, -18.0, 18.0, "formation", red)
    add_swales(parts, "plain", -10.2, 10.8, -18.0, 18.0, "formation", red_deep)
    add_carriageway(parts, "main", -4.2, 4.2, 0.1, -18.0, -2.0, "formation", verge=False)
    add_box(parts, "floodway", "formation", (-4.4, 4.4, 0.02, 0.1, -2.0, 4.5), CONCRETE, 0.62, 0.06, "CarriagewayLane")
    add_carriageway(parts, "flood", -4.2, 4.2, 0.1, -2.0, 4.5, "floodway", dashed=False, verge=False)
    add_carriageway(parts, "north", -4.2, 4.2, 0.1, 4.5, 18.0, "formation", verge=False)
    add_carriageway(parts, "passing", 4.2, 7.4, 0.1, 2.0, 14.0, "formation", verge=False)
    add_box(parts, "verge_l", "formation", (-7.2, -4.55, 0.12, 0.22, -18.0, 18.0), (0.08, 0.48, 0.18), 0.7, 0.02, "GravelShoulder")
    add_box(parts, "verge_r", "formation", (4.55, 8.4, 0.12, 0.22, -18.0, 18.0), (0.10, 0.32, 0.68), 0.55, 0.04, "GravelShoulder")
    add_guideposts(parts, "gp_l", -5.8, -16.0, 16.0, "formation", 6)
    add_guideposts(parts, "gp_r", 8.0, -16.0, 16.0, "formation", 6)
    add_turnout(parts, "rest_bay", -9.4, -5.6, 6.0, 12.5, 0.08, "formation", (0.62, 0.42, 0.28))
    add_culvert(parts, "floodway_culvert", -6.0, 6.0, -0.4, 0.8, "formation")
    add_furniture(
        parts,
        0.1,
        beacon=(-8.6, -12.0),
        gauge=(3.2, 0.6),
        vms=(-8.4, 4.0),
        sign=(8.4, 13.5),
        planters=[(-7.2, -6.0), (7.6, -8.0)],
        parent="formation",
    )
    return parts


def gwydir_parts():
    parts = []
    granite = (0.52, 0.50, 0.48)
    granite_dark = (0.34, 0.33, 0.32)
    add_box(parts, "formation", None, (-7.4, 7.6, 0.0, 0.1, -16.0, 16.0), granite_dark, 0.84, 0.04, "Formation")
    add_box(parts, "rock_cut_l", "formation", (-9.4, -3.85, 0.0, 0.82, -16.0, 16.0), granite, 0.78, 0.06, "RockCutFace")
    add_box(parts, "rock_cut_r_a", "formation", (3.85, 9.2, 0.0, 0.74, -16.0, 1.0), granite, 0.8, 0.05, "RockCutFace")
    add_box(parts, "rock_cut_r_b", "formation", (3.85, 8.6, 0.0, 0.62, 1.0, 16.0), granite_dark, 0.8, 0.05, "RockCutFace")
    add_box(parts, "rock_notch", "formation", (3.3, 5.8, 0.0, 0.35, 4.0, 9.5), (0.40, 0.38, 0.36), 0.86, 0.03, "RestTurnoutBay")
    add_carriageway(parts, "main", -3.15, 3.15, 0.12, -16.0, 16.0, "formation")
    add_guardrail(parts, "rail_l", -3.35, 0.12, -15.0, 15.0, "formation")
    add_guardrail(parts, "rail_r", 3.28, 0.12, -15.0, 3.2, "formation")
    add_guideposts(parts, "gp_l", -3.7, -14.0, 14.0, "formation", 4)
    add_culvert(parts, "culvert", -3.4, 3.4, 10.2, 11.4, "formation")
    add_furniture(
        parts,
        0.12,
        beacon=(-3.05, -13.5),
        gauge=(2.4, -10.0),
        vms=(-2.2, 12.4),
        sign=(2.2, -6.5),
        planters=[(-2.6, 6.5), (2.5, 6.2)],
        parent="formation",
    )
    return parts


def bruxner_parts():
    parts = []
    ridge = (0.40, 0.38, 0.30)
    add_box(parts, "formation", None, (-8.0, 8.0, 0.0, 0.1, -18.0, -6.0), ridge, 0.86, 0.03, "Formation")
    add_box(parts, "abutment_s", "formation", (-4.2, 4.2, 0.0, 1.35, -6.2, -4.2), CONCRETE, 0.72, 0.08, "CutFillBatter")
    add_box(parts, "pier_a", "formation", (-0.45, 0.45, 0.0, 1.28, -1.3, -0.3), CONCRETE, 0.7, 0.1, "BridgePier")
    add_box(parts, "pier_b", "formation", (-0.45, 0.45, 0.0, 1.28, 2.4, 3.4), CONCRETE, 0.7, 0.1, "BridgePier")
    add_box(parts, "bridge_deck", "abutment_s", (-3.6, 3.6, 1.28, 1.5, -5.4, 6.2), CONCRETE, 0.64, 0.08, "BridgeDeck")
    add_box(parts, "abutment_n", "bridge_deck", (-4.4, 4.4, 0.0, 1.35, 5.6, 8.0), CONCRETE, 0.72, 0.08, "CutFillBatter")
    add_box(parts, "ridge_fill", "abutment_n", (-7.4, 7.2, 0.0, 0.95, 7.6, 18.0), ridge, 0.88, 0.03, "CutFillBatter")
    add_carriageway(parts, "south", -3.4, 3.4, 0.12, -18.0, -5.0, "formation")
    add_carriageway(parts, "span", -3.2, 3.2, 1.5, -5.0, 6.0, "bridge_deck")
    add_carriageway(parts, "ridge", -3.4, 3.4, 0.98, 6.0, 18.0, "ridge_fill")
    add_guardrail(parts, "rail_l", -3.45, 1.5, -4.8, 5.8, "bridge_deck")
    add_guardrail(parts, "rail_r", 3.35, 1.5, -4.8, 5.8, "bridge_deck")
    add_guideposts(parts, "gp_l", -4.3, -16.0, -7.0, "formation", 3)
    add_guideposts(parts, "gp_r", 4.4, 9.0, 16.0, "ridge_fill", 3)
    add_turnout(parts, "rest_bay", 3.8, 7.0, 10.0, 15.5, 0.95, "ridge_fill", (0.48, 0.40, 0.28))
    add_batters(parts, "valley", -7.6, -4.0, 4.0, 7.6, 0.4, -18.0, -8.0, "formation", ridge)
    add_furniture(
        parts,
        0.12,
        beacon=(-5.4, -14.0),
        gauge=(-2.6, -6.6),
        vms=(5.2, 12.0),
        sign=(-5.2, -9.0),
        planters=[(-6.0, -12.0), (5.4, 16.0)],
        parent="formation",
    )
    return parts


def new_england_parts():
    parts = []
    cream = (0.74, 0.70, 0.60)
    basalt = (0.48, 0.50, 0.52)
    add_box(parts, "formation", None, (-12.0, 12.0, 0.0, 0.1, -18.0, -8.0), cream, 0.88, 0.02, "Formation")
    add_box(parts, "crest_fill", "formation", (-11.0, 11.0, 0.0, 1.15, -8.0, 8.0), basalt, 0.84, 0.04, "CutFillBatter")
    add_box(parts, "north_fill", "crest_fill", (-10.0, 10.0, 0.0, 0.28, 8.0, 18.0), cream, 0.88, 0.02, "CutFillBatter")
    add_batters(parts, "crest", -11.5, -5.2, 5.2, 11.5, 0.45, -18.0, 18.0, "formation", cream)
    add_shoulders(parts, "crest", -5.2, -4.0, 4.0, 5.4, 0.12, -18.0, -8.0, "formation", cream)
    add_carriageway(parts, "south", -3.8, 3.8, 0.16, -18.0, -8.0, "formation")
    add_carriageway(parts, "crest", -3.8, 3.8, 1.18, -8.0, 8.0, "crest_fill")
    add_carriageway(parts, "north", -3.8, 3.8, 0.32, 8.0, 18.0, "north_fill")
    add_guideposts(parts, "gp_l", -5.6, -16.0, -8.5, "formation", 3)
    add_guideposts(parts, "gp_r", 5.7, 8.5, 16.0, "north_fill", 3)
    add_turnout(parts, "rest_bay", -10.2, -4.4, -2.0, 5.5, 1.15, "crest_fill", cream)
    add_culvert(parts, "culvert", -4.5, 4.5, 12.0, 13.2, "north_fill")
    add_furniture(
        parts,
        1.18,
        beacon=(-4.8, -1.5),
        gauge=(4.6, 2.0),
        vms=(-6.5, 3.5),
        sign=(6.2, -4.0),
        planters=[(-8.4, 1.0), (7.4, 0.4)],
        parent="crest_fill",
    )
    return parts


def pacific_parts():
    parts = []
    add_box(parts, "formation", None, (-9.5, 9.5, 0.0, 0.12, -20.0, 20.0), (0.42, 0.44, 0.46), 0.9, 0.04, "Formation")
    for index, z in enumerate((-14.0, -7.0, 0.0, 7.0, 14.0)):
        add_box(parts, f"pier_{index}", "formation", (-0.55, 0.55, 0.0, 4.15, z - 0.45, z + 0.45), CONCRETE, 0.62, 0.1, "BridgePier")
        add_box(parts, f"hammer_{index}", f"pier_{index}", (-6.4, 6.4, 3.85, 4.15, z - 0.35, z + 0.35), CONCRETE, 0.6, 0.12, "BridgePier")
    add_box(parts, "bridge_deck", "pier_2", (-7.4, 7.4, 4.15, 4.4, -20.0, 20.0), CONCRETE, 0.58, 0.1, "BridgeDeck")
    add_box(parts, "median", "bridge_deck", (-0.28, 0.28, 4.4, 5.15, -19.5, 19.5), CONCRETE, 0.55, 0.12, "MedianBarrier")
    add_carriageway(parts, "west", -6.8, -0.55, 4.4, -20.0, 20.0, "bridge_deck", dashed=True)
    add_carriageway(parts, "east", 0.55, 6.8, 4.4, -20.0, 20.0, "bridge_deck", dashed=True)
    add_guardrail(parts, "rail_l", -7.05, 4.4, -19.0, 19.0, "bridge_deck")
    add_guardrail(parts, "rail_r", 7.0, 4.4, -19.0, 19.0, "bridge_deck")
    add_turnout(parts, "rest_bay", 8.0, 9.4, -6.0, 4.0, 0.12, "formation", (0.55, 0.56, 0.58))
    add_furniture(
        parts,
        4.42,
        beacon=(-5.6, -16.0),
        gauge=(0.9, -14.5),
        vms=(2.2, 15.0),
        sign=(-6.2, 12.5),
        planters=[(8.1, -2.0), (8.1, 1.5)],
        parent="bridge_deck",
    )
    return parts


def sunshine_parts():
    parts = []
    ochre = (0.64, 0.46, 0.26)
    add_box(parts, "formation", None, (-9.0, 8.5, 0.0, 0.1, -18.0, 18.0), ochre, 0.86, 0.03, "Formation")
    add_box(parts, "median_stub", "formation", (-0.4, 0.45, 0.1, 0.85, -18.0, -6.5), CONCRETE, 0.55, 0.12, "MedianBarrier")
    add_carriageway(parts, "mway_l", -5.4, -0.7, 0.12, -18.0, -6.0, "formation", dashed=False)
    add_carriageway(parts, "mway_r", 0.75, 5.2, 0.12, -18.0, -6.0, "formation", dashed=False)
    add_carriageway(parts, "bend_a", -2.2, 4.6, 0.12, -7.0, 1.5, "formation")
    add_carriageway(parts, "bend_b", -1.0, 5.6, 0.12, 0.5, 8.0, "formation")
    add_carriageway(parts, "bend_c", -5.2, 1.4, 0.12, 7.0, 18.0, "formation")
    add_beam(
        parts,
        "kink_a",
        "formation",
        (1.2, 0.2, -6.2, 2.4, 0.22, -0.2, 0.08, 1.6),
        BITUMEN,
        0.5,
        0.03,
        "CarriagewayLane",
    )
    add_beam(
        parts,
        "kink_b",
        "formation",
        (2.2, 0.2, 6.5, -1.6, 0.22, 10.5, 0.08, 1.5),
        BITUMEN,
        0.5,
        0.03,
        "CarriagewayLane",
    )
    add_batters(parts, "hinter", -8.4, -5.6, 5.8, 8.2, 0.7, -4.0, 16.0, "formation", ochre)
    add_guardrail(parts, "rail_out", 6.6, 0.12, 2.0, 14.0, "formation")
    add_guideposts(parts, "gp_l", -6.2, -16.0, -7.0, "formation", 3)
    add_guideposts(parts, "gp_r", 2.4, 8.0, 16.0, "formation", 3)
    add_turnout(parts, "rest_bay", -8.2, -5.4, 8.5, 14.5, 0.1, "formation", (0.58, 0.48, 0.32))
    add_culvert(parts, "culvert", -2.0, 4.0, 3.6, 4.8, "formation")
    add_furniture(
        parts,
        0.12,
        beacon=(-6.6, -14.0),
        gauge=(6.2, -12.0),
        vms=(6.0, 6.0),
        sign=(-6.8, -8.5),
        planters=[(-7.4, 10.0), (6.4, -4.0)],
        parent="formation",
    )
    return parts


def bruce_parts():
    parts = []
    sand = (0.78, 0.68, 0.42)
    add_box(parts, "formation", None, (-10.5, 10.5, 0.0, 0.1, -20.0, -4.0), sand, 0.9, 0.02, "Formation")
    add_box(parts, "abutment_s", "formation", (-6.0, 6.0, 0.0, 1.05, -5.0, -2.6), CONCRETE, 0.7, 0.08, "CutFillBatter")
    add_box(parts, "pier_a", "formation", (-3.2, -2.2, 0.0, 1.0, 0.2, 1.3), CONCRETE, 0.68, 0.1, "BridgePier")
    add_box(parts, "pier_b", "formation", (2.2, 3.2, 0.0, 1.0, 0.2, 1.3), CONCRETE, 0.68, 0.1, "BridgePier")
    add_box(parts, "bridge_deck", "abutment_s", (-5.6, 5.6, 1.02, 1.24, -4.2, 6.4), WHITE, 0.5, 0.08, "BridgeDeck")
    add_box(parts, "abutment_n", "bridge_deck", (-6.2, 6.2, 0.0, 1.05, 5.4, 8.0), CONCRETE, 0.7, 0.08, "CutFillBatter")
    add_box(parts, "north_fill", "abutment_n", (-10.0, 10.0, 0.0, 0.16, 7.4, 20.0), sand, 0.9, 0.02, "Formation")
    add_shoulders(parts, "plain", -6.6, -5.2, 5.2, 6.8, 0.1, -20.0, -4.5, "formation", sand)
    add_shoulders(parts, "north", -6.6, -5.2, 5.2, 6.8, 0.16, 8.0, 20.0, "north_fill", sand)
    add_carriageway(parts, "south", -5.0, 5.0, 0.14, -20.0, -3.6, "formation")
    add_carriageway(parts, "span", -5.0, 5.0, 1.24, -3.6, 5.8, "bridge_deck")
    add_carriageway(parts, "north", -5.0, 5.0, 0.2, 5.8, 20.0, "north_fill")
    add_guardrail(parts, "rail_l", -5.25, 1.24, -3.8, 5.6, "bridge_deck")
    add_guardrail(parts, "rail_r", 5.2, 1.24, -3.8, 5.6, "bridge_deck")
    add_guideposts(parts, "gp_l", -7.2, -18.0, -6.0, "formation", 4)
    add_guideposts(parts, "gp_r", 7.3, 9.0, 18.0, "north_fill", 4)
    add_turnout(parts, "rest_bay", 6.8, 10.0, 10.0, 16.5, 0.16, "north_fill", sand)
    add_batters(parts, "plain", -10.2, -7.4, 7.4, 10.2, 0.28, -20.0, 20.0, "formation", sand)
    add_furniture(
        parts,
        0.14,
        beacon=(-8.2, -15.0),
        gauge=(-4.6, -4.4),
        vms=(7.6, 12.5),
        sign=(-8.0, -8.0),
        planters=[(-8.6, 12.0), (8.4, -12.0)],
        parent="formation",
    )
    return parts


def cook_parts():
    parts = []
    cliff = (0.36, 0.28, 0.22)
    boulder = (0.48, 0.40, 0.32)
    add_box(parts, "formation", None, (-7.2, 10.5, 0.0, 0.1, -16.0, 16.0), cliff, 0.86, 0.03, "Formation")
    heights = (0.72, 1.05, 1.22, 0.84, 1.12, 0.64, 0.96, 0.78)
    for index, height in enumerate(heights):
        z0 = -16.0 + index * 4.0
        add_box(
            parts,
            f"boulder_{index}",
            "formation",
            (-8.6, -3.35 - (index % 3) * 0.18, 0.0, height, z0, z0 + 3.4),
            cliff if index % 2 == 0 else boulder,
            0.82,
            0.04,
            "RockCutFace",
        )
    add_carriageway(parts, "main", -2.2, 3.4, 0.12, -16.0, 16.0, "formation")
    add_guardrail(parts, "sea_rail", 3.55, 0.12, -15.0, 4.0, "formation")
    add_box(parts, "lookout_deck", "formation", (3.3, 9.6, 0.1, 0.28, 4.2, 13.4), (0.82, 0.78, 0.68), 0.6, 0.06, "RestTurnoutBay")
    add_guardrail(parts, "look_rail", 9.2, 0.28, 4.6, 12.8, "lookout_deck")
    add_box(parts, "lookout_kerb", "lookout_deck", (3.5, 9.4, 0.28, 0.48, 4.3, 4.55), CONCRETE, 0.6, 0.08, "RestTurnoutBay")
    add_guideposts(parts, "gp", 4.0, -14.0, 2.5, "formation", 4)
    add_culvert(parts, "culvert", -2.0, 3.2, -8.2, -7.0, "formation")
    add_furniture(
        parts,
        0.12,
        beacon=(1.4, -13.0),
        gauge=(2.6, -6.0),
        vms=(5.2, 8.6),
        sign=(6.4, 6.2),
        planters=[(4.2, 10.4), (7.2, 11.2)],
        parent="formation",
    )
    return parts


def eyre_parts():
    parts = []
    lime = (0.88, 0.84, 0.74)
    add_box(parts, "formation", None, (-9.0, 12.4, 0.0, 0.08, -24.0, 24.0), lime, 0.92, 0.02, "Formation")
    add_shoulders(parts, "plain", -5.6, -3.5, 3.5, 5.8, 0.08, -24.0, 24.0, "formation", lime)
    add_carriageway(parts, "straight", -3.4, 3.4, 0.1, -24.0, 24.0, "formation")
    add_guideposts(parts, "gp_l", -6.2, -22.0, 22.0, "formation", 7)
    add_guideposts(parts, "gp_r", 6.2, -22.0, -2.0, "formation", 4)
    add_turnout(parts, "bunda_bay", 3.6, 10.6, -1.0, 9.5, 0.08, "formation", lime)
    add_box(parts, "cliff_wall", "formation", (9.4, 12.4, 0.0, 1.15, -1.2, 9.8), (0.9, 0.88, 0.78), 0.8, 0.04, "RockCutFace")
    add_guardrail(parts, "cliff_rail", 10.0, 0.1, -0.6, 9.2, "bunda_bay")
    add_box(parts, "wildlife_post_a", "bunda_bay", (6.2, 6.4, 0.1, 2.3, 2.0, 2.2), GALV, 0.4, 0.5, "WildlifeAdvisoryBoard")
    add_box(parts, "wildlife_post_b", "bunda_bay", (8.3, 8.5, 0.1, 2.3, 2.0, 2.2), GALV, 0.4, 0.5, "WildlifeAdvisoryBoard")
    add_box(parts, "wildlife_board", "wildlife_post_a", (6.05, 8.7, 1.15, 2.35, 1.9, 2.08), (0.93, 0.78, 0.12), 0.4, 0.1, "WildlifeAdvisoryBoard")
    add_culvert(parts, "culvert", -3.6, 3.6, 14.0, 15.2, "formation")
    add_furniture(
        parts,
        0.1,
        beacon=(-7.2, -18.0),
        gauge=(4.6, 4.5),
        vms=(-7.0, 16.0),
        sign=(-6.6, 8.0),
        planters=[(5.2, 7.2), (8.6, 7.4)],
        parent="formation",
    )
    return parts


def karri_parts():
    parts = []
    litter = (0.26, 0.18, 0.12)
    add_box(parts, "formation", None, (-7.2, 7.2, 0.0, 0.08, -16.0, 16.0), litter, 0.9, 0.02, "Formation")
    add_shoulders(parts, "avenue", -4.6, -3.3, 3.3, 4.6, 0.08, -16.0, 16.0, "formation", litter)
    add_carriageway(parts, "main", -3.15, 3.15, 0.1, -16.0, 16.0, "formation", bitumen=(0.07, 0.07, 0.08))
    add_box(parts, "arch_post_l", "formation", (-4.15, -3.7, 0.08, 4.15, -13.6, -13.15), TIMBER, 0.62, 0.06, "AvenueGateway")
    add_box(parts, "arch_post_r", "formation", (3.7, 4.15, 0.08, 4.15, -13.6, -13.15), TIMBER, 0.62, 0.06, "AvenueGateway")
    add_box(parts, "arch_beam", "arch_post_l", (-4.3, 4.3, 3.75, 4.25, -13.7, -13.05), TIMBER, 0.58, 0.08, "AvenueGateway")
    add_box(parts, "arch_board", "arch_beam", (-1.3, 1.3, 3.15, 3.75, -13.55, -13.2), GREEN, 0.42, 0.1, "RouteSign")
    for index, z in enumerate((-10.0, -6.0, -2.0, 2.0, 6.0, 10.0, 14.0)):
        add_box(parts, f"socket_l_{index}", "formation", (-6.3, -5.7, 0.08, 0.62, z, z + 0.55), TIMBER, 0.7, 0.04, "PlanterSocket")
        add_box(parts, f"socket_r_{index}", "formation", (5.7, 6.3, 0.08, 0.62, z, z + 0.55), TIMBER, 0.7, 0.04, "PlanterSocket")
    add_guideposts(parts, "gp_l", -4.9, -12.0, 14.0, "formation", 5)
    add_turnout(parts, "rest_bay", 4.6, 6.8, -8.5, -3.5, 0.08, "formation", litter)
    add_culvert(parts, "culvert", -3.4, 3.4, 4.6, 5.6, "formation")
    add_furniture(
        parts,
        0.1,
        beacon=(-5.4, -14.6),
        gauge=(4.8, 12.4),
        vms=(4.9, -6.2),
        sign=(-5.2, 8.4),
        planters=[(-6.2, -14.2), (5.6, -14.2)],
        parent="formation",
    )
    return parts


def continental_models() -> list[dict]:
    common = dict(
        epoch_from=2013,
        epoch_to=2026,
        clips=CLIPS,
        triggers=TRIGGERS,
        morphs=MORPHS,
        joints=[
            ("formation", None, 0.02, 12.0, 40000.0),
            ("beacon_mast", 0, 0.08, 3.0, 42.0),
            ("beacon_head", 1, 1.15, 0.4, 6.0),
            ("flood_gauge_staff", 0, 0.05, 1.8, 9.0),
            ("flood_gauge_slider", 3, 0.4, 0.35, 1.1),
            ("vms_post", 0, 0.06, 2.3, 28.0),
            ("vms_panel", 5, 0.9, 0.9, 11.0),
            ("route_board", 0, 0.08, 1.2, 16.0),
        ],
    )
    rows = [
        dict(
            slug="corridor-newell-highway-a39",
            title="Newell Highway A39 red-soil plain corridor",
            blurb="A characteristic inland public-highway segment: red cut-and-fill batters, a concrete floodway with depth-gauge bands, and a short overtaking lane. Flora stay on planting sockets.",
            reference="Public Newell Highway A39 character between 2013 and 2026. Not a survey alignment.",
            tint=(0.55, 0.28, 0.16),
            seed=11201,
            mass=220000.0,
            coat=0.18,
            lat=-30.3,
            lon=149.8,
            elev=210.0,
            hz=(90.0, 240.0),
            cut=0.6,
            batter=0.33,
            gorge=6.0,
            taxon="eucalyptus-blakelyi",
            parts=newell_parts(),
        ),
        dict(
            slug="corridor-gwydir-highway-b76",
            title="Gwydir Highway B76 Gibraltar Range rock-cut",
            blurb="A narrow public escarpment carriageway between tall granite rock-cut faces, with W-beam guardrail and a notch turnout.",
            reference="Public Gwydir Highway B76 rock-cut grade. Manufactured cut faces only.",
            tint=(0.48, 0.47, 0.45),
            seed=11202,
            mass=310000.0,
            coat=0.12,
            lat=-29.6,
            lon=152.3,
            elev=980.0,
            hz=(80.0, 210.0),
            cut=3.4,
            batter=0.25,
            gorge=8.0,
            taxon="eucalyptus-pauciflora",
            parts=gwydir_parts(),
        ),
        dict(
            slug="corridor-bruxner-highway-b60",
            title="Bruxner Highway B60 ridge-and-valley corridor",
            blurb="A public Northern Rivers highway segment that climbs from a valley abutment onto a short bridge deck and a ridge fill.",
            reference="Public Bruxner Highway B60 ridge-and-valley character. The span is a manufactured deck, not a water body.",
            tint=(0.42, 0.40, 0.32),
            seed=11203,
            mass=260000.0,
            coat=0.14,
            lat=-28.9,
            lon=152.8,
            elev=140.0,
            hz=(100.0, 260.0),
            cut=1.2,
            batter=0.5,
            gorge=11.0,
            taxon="melaleuca-quinquenervia",
            parts=bruxner_parts(),
        ),
        dict(
            slug="corridor-new-england-highway-a15",
            title="New England Highway A15 tablelands crest",
            blurb="A public tablelands crest: the seal rises over a basalt fill with pale gravel shoulders and a crest turnout.",
            reference="Public New England Highway A15 crest character. Not a town cadastral survey.",
            tint=(0.62, 0.60, 0.54),
            seed=11204,
            mass=240000.0,
            coat=0.1,
            lat=-29.7,
            lon=151.7,
            elev=1060.0,
            hz=(95.0, 230.0),
            cut=1.1,
            batter=0.4,
            gorge=7.0,
            taxon="eucalyptus-viminalis",
            parts=new_england_parts(),
        ),
        dict(
            slug="corridor-pacific-highway-m1",
            title="Pacific Highway M1 coastal viaduct",
            blurb="A divided public motorway on a concrete viaduct: twin carriageways, a median barrier, hammerhead piers, and deck-mounted beacons.",
            reference="Public Pacific Highway M1 duplication character. No coastal water is baked.",
            tint=(0.62, 0.64, 0.66),
            seed=11205,
            mass=640000.0,
            coat=0.16,
            lat=-30.3,
            lon=153.1,
            elev=18.0,
            hz=(70.0, 180.0),
            cut=0.4,
            batter=0.5,
            gorge=18.0,
            taxon="casuarina-cunninghamiana",
            parts=pacific_parts(),
        ),
        dict(
            slug="corridor-sunshine-motorway-mary-valley",
            title="Sunshine Motorway and Mary Valley hinterland road",
            blurb="A public motorway stub with a median barrier bends into a single scenic hinterland carriageway and an ochre batter.",
            reference="Public Sunshine Motorway and Mary Valley road character. Hinterland flora are sockets.",
            tint=(0.60, 0.44, 0.26),
            seed=11206,
            mass=210000.0,
            coat=0.14,
            lat=-26.4,
            lon=152.9,
            elev=40.0,
            hz=(110.0, 280.0),
            cut=0.8,
            batter=0.45,
            gorge=9.0,
            taxon="eucalyptus-tereticornis",
            parts=sunshine_parts(),
        ),
        dict(
            slug="corridor-bruce-highway-north-a1",
            title="Bruce Highway A1 tropical plain creek bridge",
            blurb="A wide public tropical highway across pale verges, with a white creek-bridge deck, twin piers, and flood-gauge bands. Crops are not baked.",
            reference="Public Bruce Highway A1 north of the tropic. The creek itself is not a mesh in this folder.",
            tint=(0.74, 0.64, 0.40),
            seed=11207,
            mass=280000.0,
            coat=0.2,
            lat=-17.9,
            lon=146.0,
            elev=16.0,
            hz=(85.0, 220.0),
            cut=0.5,
            batter=0.35,
            gorge=12.0,
            taxon="corymbia-maculata",
            parts=bruce_parts(),
        ),
        dict(
            slug="corridor-captain-cook-highway-fnq",
            title="Captain Cook Highway Rex Lookout cliff road",
            blurb="A public FNQ cliff road: stacked boulder retaining cuts on one side, a sea-side guardrail, and the Rex Lookout bay.",
            reference="Public Captain Cook Highway lookout terrace. No reef water is baked.",
            tint=(0.40, 0.32, 0.26),
            seed=11208,
            mass=300000.0,
            coat=0.12,
            lat=-16.6,
            lon=145.6,
            elev=48.0,
            hz=(120.0, 300.0),
            cut=3.8,
            batter=0.25,
            gorge=10.0,
            taxon="ficus-virens",
            parts=cook_parts(),
        ),
        dict(
            slug="corridor-eyre-highway-nullarbor-a1",
            title="Eyre Highway A1 Nullarbor straight and Bunda turnout",
            blurb="A long straight public seal on pale limestone shoulders, with the Bunda turnout, a cliff-edge rail, and a wildlife advisory board.",
            reference="Public Eyre Highway A1, including the straight and the Bunda Cliffs turnout. Advisory signage is a board, not fauna.",
            tint=(0.86, 0.82, 0.72),
            seed=11209,
            mass=190000.0,
            coat=0.08,
            lat=-31.7,
            lon=128.8,
            elev=90.0,
            hz=(60.0, 160.0),
            cut=0.3,
            batter=0.25,
            gorge=5.0,
            taxon="public-nullarbor-verge-socket",
            parts=eyre_parts(),
        ),
        dict(
            slug="corridor-sw-wa-karri-coast-highway",
            title="Karri coast highway avenue carriageway",
            blurb="A public south-west carriageway with a timber gateway, dark shoulders, and a row of empty planting sockets where avenue flora are referenced rather than meshed.",
            reference="Public south-west Western Australia coast highway. Karri individuals belong in eco-intent via planting sockets.",
            tint=(0.22, 0.16, 0.12),
            seed=11210,
            mass=160000.0,
            coat=0.1,
            lat=-34.6,
            lon=116.1,
            elev=80.0,
            hz=(140.0, 320.0),
            cut=0.5,
            batter=0.4,
            gorge=6.0,
            taxon="eucalyptus-diversicolor",
            parts=karri_parts(),
        ),
    ]
    models = []
    for row in rows:
        item = dict(common)
        item.update(row)
        item["joints"] = list(common["joints"])
        item["joints"][0] = ("formation", None, 0.02, 12.0, item["mass"] * 0.72)
        models.append(_model(**item))
    return models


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
        return geom
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        radius = max(r0, r1)
        return (cx - radius, cx + radius, y0, y1, cz - radius, cz + radius)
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
        span_m = min(abs(x1 - x0), abs(y1 - y0), abs(z1 - z0))
        bevel = 0.0 if span_m < 0.25 else min(0.12, span_m * 0.16)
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
    return _beam_rings(geom)


def validate_parts(model: dict) -> None:
    keys = [part[0] for part in model["parts"]]
    if len(keys) != len(set(keys)):
        raise RuntimeError(f"duplicate part keys in {model['slug']}")
    known = set(keys)
    for part in model["parts"]:
        parent = part[1]
        if parent and parent not in known:
            raise RuntimeError(f"{model['slug']} part {part[0]} missing parent {parent}")
        for ring in sections_for(part):
            for point in ring:
                if point[1] < -0.001:
                    raise RuntimeError(f"{model['slug']} part {part[0]} drops below y=0 ({point[1]})")


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-12 made-world highway segment. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh and no natural biome terrain. Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        'let carved = capability.invoke("qualia.openworld.carve_spline_roads_rivers_bridges_tunnels", {',
        f"    corridor_length_m: {n(length)}, road_width_m: {n(min(width, 18.0))}, mean_cut_depth_m: {n(model['cut'])},",
        f"    batter_slope: {n(model['batter'])}, gorge_span_m: {n(model['gorge'])}",
        "});",
        'let geo_vec = capability.invoke("hypermedia.locus.transcode_geospatial_vector", {',
        f"    lon: {n(model['lon'])}, lat: {n(model['lat'])}, zoom: 9",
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
        "    bands: [8, 2], band_strength: 0.32, roughness: 0.48, metallic: 0.0400",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.46, metallic: 0.0400, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"swing_twist_rad:[0.2000,0.2000,-{n(swing)},{n(swing)}],"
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
            f'iri:"{entity}#{name}",world_position_m:[0.0,{n(0.15 + index * 0.12)},0.0],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    morph_bits = []
    for morph_index, morph in enumerate(model["morphs"]):
        delta = 0.008 if morph_index == 0 else 0.012
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0,{n(delta * 0.4)},0.003]}}]"
            "}"
        )
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.5, height * 0.4))}, actor_group_iri: "{entity}#formation", context_iri: "{entity}"',
        "});",
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.5, height * 0.4))}, actor_group_iri: "{entity}#formation", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_dry = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 0.98)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.006, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_wet = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 1.02)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.004, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchors = {
        "trigger_corridor_waypoint_enter": "formation",
        "trigger_rest_bay_pullover": "formation",
        "trigger_wildlife_dusk_advisory": "beacon_head",
        "trigger_epoch_roadworks_or_upgrade": "vms_panel",
    }
    for trigger in model["triggers"]:
        anchor = anchors.get(trigger, "formation")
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
        f"        length_m: [{n(length * 0.5)}, {n(length * 1.4)}],",
        f"        width_m: [{n(width * 0.5)}, {n(width * 1.4)}],",
        f"        height_m: [{n(height * 0.5)}, {n(height * 1.4)}],",
        f"        mass_kg: [{n(model['mass'] * 0.6)}, {n(model['mass'] * 1.6)}]",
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
        '        { id: "datum", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.5, inv_mass: 0.0 },',
        '        { id: "beacon", position: [0.0, 2.8, 0.2], velocity: [0.02, 0.0, 0.0], radius: 0.2, inv_mass: 0.08 }',
        "    ],",
        "    area_override: { bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 20.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [1.2, 0.0, 0.2] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.7",
        "});",
        'let kf_beacon = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.8, value: [0.0, 0.6, 0.0] },",
        "        { time: 1.6, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.6, easing: "smoothstep", property: "rotation"',
        "});",
        'let kf_gauge = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.2, 0.0] },",
        "        { time: 1.0, value: [0.0, 1.2, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.4, easing: "smoothstep", property: "position"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 0.2, 0.0], target: [0.35, 1.6, 0.4], pole: [0.2, 1.2, 0.0], upper_length: 0.8, lower_length: 0.7",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.02, 0.0], curr_rotation: [0.0, 0.1305, 0.0, 0.9914], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: 0.1 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 420, max_error: 0.2 });',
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
        "    sources: [{ position: [0.0, 2.4, 0.0], e_amplitude: [4.0, 3.2, 1.2], wavelength_nm: 590.0, phase: 0.0, stokes: [0.1, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 2.8, 0.0], dipole_moment: [0.02, 0.01, 0.0], carrier_hz: 433000000.0, potential_v: 12.0, label: "wildlife_beacon_bus" }],',
        f'    constitutive: {{ epsilon_r: 6.0, mu_r: 1.0, conductivity_s_per_m: 0.01, model: "made_world_highway", label: "{slug} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.1 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.16 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1600, amplitude: 0.08 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 700.0, q: 0.7, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.02, fade_out_seconds: 0.04 },",
        "        { audio: tone_high, gain: 0.22, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.03 }",
        "    ],",
        "    master_gain: 0.55",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "highway_tyre_and_beacon_v1"',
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
        "    { key: \"lods/impostor-emf.10d\", resource: impo_bake.asset },",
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

// {slug} corridor actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.
// Clips: beacon_yaw_dusk_advisory, flood_gauge_rise, vms_panel_hinge, wet_sheen_settle.
// Morphs: WetBitumenRainSheen, BeaconLampPulse.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{entity}",
        domain: "made_world",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "open_carriageway",
        epoch_year: clamp(epoch_year, {float(model["epoch_from"])}, {float(model["epoch_to"])}),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wetness_01: f64) {{
    let two_pi = 6.283185307179586;
    let beacon = 0.5 + 0.5 * math.sin(two_pi * 0.5 * time_s);
    return {{
        clip_beacon_yaw_dusk_advisory: beacon,
        clip_flood_gauge_rise: clamp(wetness_01, 0.0, 1.0),
        morph_WetBitumenRainSheen: clamp(wetness_01, 0.0, 1.0),
        morph_BeaconLampPulse: beacon,
        traffic_speed_ms: clamp(speed_ms, 0.0, 36.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_bay = if distance_m < 40.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity: near_bay,
        named_triggers: "{triggers}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, daylight_01: f64) {{
    let dusk = 1.0 - clamp(daylight_01, 0.0, 1.0);
    return {{
        macro_id: macro_id,
        wildlife_advisory_lamp: dusk,
        epoch_blend: clamp(daylight_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "prop_structure",
        load_01: clamp(load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} public corridor grounded at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, {float(model["epoch_from"])});
let sample_tick = on_tick(16.0, 1.0, 0.35);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.25);
let sample_summary = summarize_observation(0.4, 2.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    title = model["title"]
    taxon = model["taxon"]
    sockets = "\n".join(
        f"    poiesis:hasSocket <{entity}#{name}> ;"
        for name in (
            "carriageway_lane",
            "gravel_shoulder",
            "drainage_swale",
            "cut_fill_batter",
            "bridge_deck",
            "rest_turnout_bay",
            "socket_wildlife_beacon",
            "socket_flood_gauge",
            "socket_vms_panel",
        )
    )
    index = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a poiesis:EngineeredArtefact ;
    dct:title "{title}" ;
    poiesis:primaryArtefact <{entity}#artefact> .
"""
    artefact = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a poiesis:PublicHighwayCorridor ;
    dct:title "{title}" ;
    poiesis:hasPlantingSocket <https://ecopunk.org/entity/taxa/{taxon}> ;
    poiesis:hasStockingSocket <{entity}#socket-stocking-aref> ;
{sockets}
    poiesis:curbMassKg "{model["mass"]}"^^xsd:decimal ;
    poiesis:groundContact "formation_y_0" ;
    poiesis:epochFrom {model["epoch_from"]} ;
    poiesis:epochTo {model["epoch_to"]} ;
    poiesis:publicRouteSampleLat "{model["lat"]}"^^xsd:decimal ;
    poiesis:publicRouteSampleLon "{model["lon"]}"^^xsd:decimal .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#CorridorShape> a sh:NodeShape ;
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
    span_m = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span_m * 0.65, 3)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.6, "looping": True, "stride_m": 0.0}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 40.0, "kind": "corridor_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:CarriagewayLane", "id": "carriageway_lane", "max_concurrent": 4},
        {"affordance_iri": "poiesis:RestTurnoutBay", "id": "rest_turnout_bay", "max_concurrent": 3},
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "max_concurrent": 8},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 2},
        {"affordance_iri": "poiesis:WildlifeBeacon", "id": "socket_wildlife_beacon", "max_concurrent": 1},
    ]
    plenum["persistence_provenance"]["historical_epoch_clock"] = {
        "valid_from_year": model["epoch_from"],
        "valid_to_year": model["epoch_to"],
        "note": "Public highway segment. Route sample is regional, not a street address.",
    }
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone made-world corridor (`{model["slug"]}`), one directory, one highway segment.

{model["blurb"]}

{model["reference"]}

Authored geometric interpretation of a public route, not a survey model and not a street address. Basal contact on y = 0.0 m, +Y up, +Z forward. Manufactured carriageway, shoulders, swales, batters, bridge decks, and sign furniture only. Planting and stocking sockets are `poiesis:hasPlantingSocket` and `poiesis:hasStockingSocket` references to `https://ecopunk.org/entity/taxa/{model["taxon"]}`; this folder does not bake organisms or natural terrain.

Articulated rig: beacon head yaw, flood-gauge slider, and hinged variable-message panel. Morph `WetBitumenRainSheen` tracks rain on the seal. Triggers: waypoint entry, rest-bay pullover, dusk wildlife advisory, and epoch roadworks.

Custodianship stays with natural persons and public stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. REQ-CIVICS-001 keeps government civic readings distinct from people-led civics. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    text = scaffold.render_manifest_yaml(model["slug"], "made_world", model["title"])
    return text.replace("fiction: false", "fiction: true", 1)


def write_sources(model: dict) -> Path:
    validate_parts(model)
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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-5000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1200:])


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
    run_dir = RUNS / f"tw12-{slug}-{stamp}"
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
    stage = root / ".synth"
    if stage.is_dir():
        shutil.rmtree(stage, ignore_errors=True)
    print(f"installed {root}", flush=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-12 continental highway corridors")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in continental_models() if not selected or model["slug"] in selected]
    if selected and len(models) != len(selected):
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
