#!/usr/bin/env python3
"""TW-09: ten standalone Brisbane, Gold Coast, Cairns, and Perth venue models.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured model per directory. Writes only the slugs owned by TW-09
under C:\\github\\poiesis and this generator. Produce/preview staging stays
create-only under C:\\github\\synth\\target-prod\\runs. Does not commit.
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
import gen_tw07_melbourne as contact_kit  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")
PACKET = "TW-09"

# Part row: (key, parent|None, kind, geom, rgb, roughness, metallic, semantic)
# kind box: (x0,x1,y0,y1,z0,z1)
# kind cyl: (cx,cz,y0,y1,r0,r1)
# kind wheel: (cx,cz,radius,half_width) axle along +X, tyre contact y=0


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _wheel(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "wheel", geom, rgb, rough, metal, semantic)


def _beam(key, parent, geom, rgb, rough, metal, semantic):
    # geom: x0,y0,z0,x1,y1,z1, half_thickness, half_width
    return (key, parent, "beam", geom, rgb, rough, metal, semantic)


def _model(**kwargs):
    return kwargs


LIMESTONE = (0.84, 0.80, 0.72)
GLASS = (0.38, 0.58, 0.70)
BRONZE = (0.62, 0.42, 0.22)
CONCRETE = (0.58, 0.57, 0.55)
GRANITE = (0.55, 0.42, 0.40)
RED = (0.74, 0.09, 0.11)
WHITE = (0.92, 0.92, 0.90)
WATER = (0.22, 0.52, 0.78)
SAND = (0.76, 0.62, 0.42)
AWNING = (0.70, 0.16, 0.14)
STEEL = (0.28, 0.30, 0.33)
PINK = (0.93, 0.15, 0.42)
BRICK = (0.62, 0.26, 0.18)
TERRACOTTA = (0.78, 0.40, 0.24)
TIMBER = (0.56, 0.36, 0.20)
GALV = (0.73, 0.75, 0.77)
AQUA = (0.16, 0.62, 0.66)
CREAM = (0.90, 0.84, 0.72)


def interstate_models() -> list[dict]:
    """Characteristic public-venue massings. Not survey BIM. One model per call site."""
    door_clips = ["entry_portal_doors_open_close", "ventilation_or_sun_louvre_track"]
    civic = [
        "trigger_portal_enter_foyer",
        "trig_portal_enter_interior",
        "trig_story_capsule_anchor",
        "trig_inspect_stewardship_charter",
        "trigger_dusk_architectural_lighting",
        "trigger_steward_charter_inspect",
    ]
    glow = ["NightWindowWarmGlow", "ServiceLampPulse"]

    bcec_roofs = []
    saddle = [(-11.5, -7.2, 8.7), (-7.2, -2.6, 7.35), (-2.6, 2.6, 6.05), (2.6, 7.4, 7.35), (7.4, 13.2, 8.85)]
    for index, (z0, z1, y0) in enumerate(saddle):
        bcec_roofs.append(
            _box(f"hyperbolic_strip_{index}", "structural_shell", (-22.4, 22.4, y0, y0 + 0.55, z0, z1), (0.62, 0.66, 0.70), 0.42, 0.28, "HyperbolicRoof")
        )

    arbour_parts = [
        _box("foundation_plinth", None, (-6.2, 6.2, 0.0, 0.16, -11.2, 11.2), (0.55, 0.54, 0.52), 0.84, 0.04, "FoundationPlinth"),
    ]
    stations = [(-1.5, -9.0), (0.9, -4.5), (1.7, 0.0), (0.15, 4.5), (-1.55, 9.0)]
    for index, (cx, cz) in enumerate(stations):
        arbour_parts.append(_cyl(f"post_l_{index}", "foundation_plinth", (cx - 2.35, cz, 0.16, 4.55, 0.16, 0.22), GALV, 0.38, 0.72, "ArbourPost"))
        arbour_parts.append(_cyl(f"post_r_{index}", "foundation_plinth", (cx + 2.35, cz, 0.16, 4.55, 0.16, 0.22), GALV, 0.38, 0.72, "ArbourPost"))
        arbour_parts.append(
            _beam(f"arch_l_{index}", f"post_l_{index}", (cx - 2.35, 4.55, cz, cx, 6.55, cz, 0.16, 0.28), PINK, 0.34, 0.62, "PinkRibbon")
        )
        arbour_parts.append(
            _beam(f"arch_r_{index}", f"post_r_{index}", (cx + 2.35, 4.55, cz, cx, 6.55, cz, 0.16, 0.28), PINK, 0.34, 0.62, "PinkRibbon")
        )
        if index:
            px, pz = stations[index - 1]
            arbour_parts.append(
                _beam(f"ribbon_{index}", f"arch_l_{index}", (px, 6.55, pz, cx, 6.55, cz, 0.18, 0.42), PINK, 0.32, 0.66, "PinkRibbon")
            )
    arbour_parts += [
        _box("entry_door_leaf_l", "foundation_plinth", (-1.35, -0.08, 0.16, 2.15, -10.55, -10.32), PINK, 0.4, 0.45, "EntryDoor"),
        _box("entry_door_leaf_r", "foundation_plinth", (0.08, 1.35, 0.16, 2.15, -10.55, -10.32), GALV, 0.4, 0.55, "EntryDoor"),
        _box("story_plaque", "foundation_plinth", (3.4, 4.3, 0.16, 1.35, -9.4, -8.5), CREAM, 0.55, 0.08, "StoryPlaque"),
        _box("planter_socket_a", "foundation_plinth", (-4.15, -3.15, 0.16, 0.72, -9.35, -8.35), (0.42, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_b", "foundation_plinth", (3.15, 4.15, 0.16, 0.72, -4.7, -3.7), (0.42, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_c", "foundation_plinth", (-4.2, -3.2, 0.16, 0.72, 0.3, 1.3), (0.42, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_d", "foundation_plinth", (3.2, 4.2, 0.16, 0.72, 8.3, 9.3), (0.42, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
    ]

    qut_parts = [
        _box("foundation_plinth", None, (-9.2, 9.2, 0.0, 0.35, -7.2, 8.4), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
        _box("podium", "foundation_plinth", (-8.4, 8.4, 0.35, 4.6, -6.4, 6.2), WHITE, 0.5, 0.06, "Podium"),
        _box("atrium_glass", "podium", (-5.6, 5.6, 4.6, 16.8, -4.2, 4.8), GLASS, 0.08, 0.14, "AtriumGlazing"),
        _box("roof_canopy", "atrium_glass", (-6.4, 6.4, 16.8, 17.45, -5.0, 5.6), (0.78, 0.80, 0.82), 0.4, 0.22, "RoofCanopy"),
        _box("entry_door_leaf_l", "podium", (-1.7, -0.08, 0.35, 2.7, 6.15, 6.38), BRONZE, 0.38, 0.34, "EntryDoor"),
        _box("entry_door_leaf_r", "podium", (0.08, 1.7, 0.35, 2.7, 6.15, 6.38), BRONZE, 0.38, 0.34, "EntryDoor"),
        _box("entry_canopy", "podium", (-3.4, 3.4, 2.85, 3.15, 6.1, 8.3), (0.82, 0.78, 0.68), 0.42, 0.12, "EntryCanopy"),
    ]
    for index, z0 in enumerate((-3.6, -1.8, 0.0, 1.8, 3.6)):
        qut_parts.append(
            _box(f"solar_fin_{index}", "atrium_glass", (-8.7, -8.28, 4.8, 15.6, z0, z0 + 0.28), (0.72, 0.45, 0.18), 0.36, 0.48, "SolarFin")
        )
    qut_parts += [
        _box("planter_socket_l", "foundation_plinth", (-8.4, -6.9, 0.35, 1.05, 5.6, 7.2), (0.42, 0.33, 0.24), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_r", "foundation_plinth", (6.9, 8.4, 0.35, 1.05, 5.6, 7.2), (0.42, 0.33, 0.24), 0.8, 0.04, "PlanterSocket"),
    ]

    beirne_parts = [
        _box("foundation_plinth", None, (-8.6, 8.6, 0.0, 0.4, -6.4, 7.2), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-8.0, 8.0, 0.4, 11.4, -5.8, 5.4), BRICK, 0.72, 0.04, "BuildingEnvelope"),
        _box("terracotta_cornice", "structural_shell", (-8.5, 8.5, 10.7, 11.85, -6.2, 6.0), TERRACOTTA, 0.58, 0.06, "TerracottaCornice"),
        _box("parapet", "terracotta_cornice", (-8.2, 8.2, 11.85, 12.7, -5.9, 5.5), BRICK, 0.7, 0.04, "Parapet"),
        _box("string_low", "structural_shell", (-8.15, 8.15, 4.15, 4.55, -5.95, 5.55), CREAM, 0.6, 0.05, "StringCourse"),
        _box("string_high", "structural_shell", (-8.15, 8.15, 7.7, 8.1, -5.95, 5.55), CREAM, 0.6, 0.05, "StringCourse"),
        _box("entry_door_leaf_l", "structural_shell", (-1.55, -0.08, 0.4, 3.15, 5.35, 5.62), TIMBER, 0.55, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "structural_shell", (0.08, 1.55, 0.4, 3.15, 5.35, 5.62), TIMBER, 0.55, 0.08, "EntryDoor"),
        _cyl("oculus", "structural_shell", (0.0, 4.6, 8.55, 9.15, 0.7, 0.7), (0.18, 0.24, 0.30), 0.12, 0.1, "Oculus"),
    ]
    for index, (x0, y0) in enumerate(((-6.2, 5.0), (-2.4, 5.0), (1.5, 5.0), (4.6, 5.0), (-6.2, 8.4), (-2.4, 8.4), (1.5, 8.4), (4.6, 8.4))):
        beirne_parts.append(
            _box(f"window_{index}", "structural_shell", (x0, x0 + 1.7, y0, y0 + 1.7, 5.25, 5.48), (0.12, 0.16, 0.20), 0.1, 0.12, "HeritageWindow")
        )
    beirne_parts += [
        _box("planter_socket_l", "foundation_plinth", (-7.8, -6.4, 0.4, 1.05, 5.8, 6.9), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_r", "foundation_plinth", (6.4, 7.8, 0.4, 1.05, 5.8, 6.9), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
    ]

    griffith_parts = [
        _box("foundation_plinth", None, (-14.5, 14.5, 0.0, 0.28, -8.0, 9.5), (0.86, 0.84, 0.78), 0.7, 0.04, "FoundationPlinth"),
        _box("column_a", "foundation_plinth", (-10.4, -9.9, 0.28, 4.6, 2.2, 2.7), WHITE, 0.45, 0.06, "Column"),
        _box("column_b", "foundation_plinth", (-3.6, -3.1, 0.28, 4.6, 2.2, 2.7), WHITE, 0.45, 0.06, "Column"),
        _box("column_c", "foundation_plinth", (3.1, 3.6, 0.28, 4.6, 2.2, 2.7), WHITE, 0.45, 0.06, "Column"),
        _box("column_d", "foundation_plinth", (9.9, 10.4, 0.28, 4.6, 2.2, 2.7), WHITE, 0.45, 0.06, "Column"),
        _box("glass_wall", "foundation_plinth", (-11.2, 11.2, 0.28, 3.9, 2.55, 2.85), GLASS, 0.08, 0.12, "CurtainGlass"),
        _box("structural_shell", "foundation_plinth", (-12.0, 12.0, 0.28, 3.5, -6.6, 2.3), WHITE, 0.48, 0.05, "BuildingEnvelope"),
        _box("timber_soffit", "column_a", (-13.6, 13.6, 4.35, 4.7, -7.2, 8.6), TIMBER, 0.55, 0.08, "TimberSoffit"),
        _box("roof_overhang", "timber_soffit", (-14.2, 14.2, 4.7, 5.15, -7.6, 9.2), WHITE, 0.4, 0.12, "RoofCanopy"),
        _box("entry_door_leaf_l", "glass_wall", (-1.6, -0.08, 0.28, 2.55, 2.82, 3.05), TIMBER, 0.5, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "glass_wall", (0.08, 1.6, 0.28, 2.55, 2.82, 3.05), TIMBER, 0.5, 0.08, "EntryDoor"),
    ]
    for index, y0 in enumerate((1.15, 1.7, 2.25, 2.8, 3.35, 3.9)):
        griffith_parts.append(
            _box(f"brise_{index}", "glass_wall", (-12.4, 12.4, y0, y0 + 0.16, 3.15, 6.4), (0.93, 0.91, 0.84), 0.4, 0.08, "BriseSoleil")
        )
    griffith_parts += [
        _box("planter_socket_l", "foundation_plinth", (-13.2, -11.6, 0.28, 0.85, 6.6, 8.2), (0.42, 0.32, 0.22), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_r", "foundation_plinth", (11.6, 13.2, 0.28, 0.85, 6.6, 8.2), (0.42, 0.32, 0.22), 0.8, 0.04, "PlanterSocket"),
    ]

    cairns_parts = [
        _box("foundation_plinth", None, (-16.0, 16.0, 0.0, 0.4, -11.0, 12.0), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-14.2, 14.2, 0.4, 5.4, -9.2, 7.4), WHITE, 0.5, 0.05, "BuildingEnvelope"),
        _box("foyer_glass", "structural_shell", (-6.0, 6.0, 0.4, 4.8, 7.4, 11.2), GLASS, 0.08, 0.12, "FoyerGlazing"),
        _box("entry_door_leaf_l", "foyer_glass", (-2.4, -0.1, 0.4, 3.1, 10.95, 11.2), TIMBER, 0.48, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "foyer_glass", (0.1, 2.4, 0.4, 3.1, 10.95, 11.2), TIMBER, 0.48, 0.08, "EntryDoor"),
        _box("truss_l", "foundation_plinth", (-15.2, -14.5, 0.4, 7.2, -8.0, -7.2), STEEL, 0.4, 0.55, "SteelTruss"),
        _box("truss_r", "foundation_plinth", (14.5, 15.2, 0.4, 7.2, -8.0, -7.2), STEEL, 0.4, 0.55, "SteelTruss"),
        _box("truss_l2", "foundation_plinth", (-15.2, -14.5, 0.4, 7.2, 4.6, 5.4), STEEL, 0.4, 0.55, "SteelTruss"),
        _box("truss_r2", "foundation_plinth", (14.5, 15.2, 0.4, 7.2, 4.6, 5.4), STEEL, 0.4, 0.55, "SteelTruss"),
    ]
    for index, z0 in enumerate((-10.2, -6.2, -2.2, 1.8, 5.8)):
        peak = 8.55 if index % 2 == 0 else 6.55
        cairns_parts.append(
            _box(f"pleat_{index}", "structural_shell", (-16.4, 16.4, peak, peak + 0.45, z0, z0 + 3.5), TIMBER, 0.52, 0.1, "PleatedRoof")
        )
    cairns_parts += [
        _box("planter_socket_l", "foundation_plinth", (-14.6, -12.8, 0.4, 1.05, 9.2, 10.8), (0.40, 0.30, 0.20), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_r", "foundation_plinth", (12.8, 14.6, 0.4, 1.05, 9.2, 10.8), (0.40, 0.30, 0.20), 0.8, 0.04, "PlanterSocket"),
    ]

    wharf_parts = [
        _box("pile_a", None, (-6.4, -5.7, 0.0, 2.35, -4.2, -3.5), CONCRETE, 0.78, 0.05, "WharfPile"),
        _box("pile_b", None, (5.7, 6.4, 0.0, 2.35, -4.2, -3.5), CONCRETE, 0.78, 0.05, "WharfPile"),
        _box("pile_c", None, (-6.4, -5.7, 0.0, 2.35, 3.4, 4.1), CONCRETE, 0.78, 0.05, "WharfPile"),
        _box("pile_d", None, (5.7, 6.4, 0.0, 2.35, 3.4, 4.1), CONCRETE, 0.78, 0.05, "WharfPile"),
        _box("terminal_deck", "pile_a", (-7.2, 7.2, 2.15, 2.55, -6.4, 6.2), (0.78, 0.76, 0.70), 0.62, 0.06, "TerminalDeck"),
        _box("structural_shell", "terminal_deck", (-5.4, 5.4, 2.55, 5.6, -4.8, 2.4), WHITE, 0.48, 0.05, "BuildingEnvelope"),
        _box("roof_canopy", "structural_shell", (-8.6, 8.6, 5.6, 6.15, -7.2, 4.8), WHITE, 0.4, 0.1, "RoofCanopy"),
        _box("aqua_fascia", "roof_canopy", (-8.7, 8.7, 5.45, 5.75, 4.5, 4.85), AQUA, 0.35, 0.2, "AquaFascia"),
        _box("entry_door_leaf_l", "structural_shell", (-1.7, -0.08, 2.55, 4.7, 2.35, 2.58), AQUA, 0.35, 0.25, "EntryDoor"),
        _box("entry_door_leaf_r", "structural_shell", (0.08, 1.7, 2.55, 4.7, 2.35, 2.58), AQUA, 0.35, 0.25, "EntryDoor"),
        _box("pontoon_pile_l", None, (-3.3, -2.7, 0.0, 0.55, 10.2, 10.8), CONCRETE, 0.8, 0.05, "PontoonPile"),
        _box("pontoon_pile_r", None, (2.7, 3.3, 0.0, 0.55, 10.2, 10.8), CONCRETE, 0.8, 0.05, "PontoonPile"),
        _box("boarding_pontoon", "pontoon_pile_l", (-4.2, 4.2, 0.45, 0.95, 8.6, 13.4), (0.20, 0.45, 0.52), 0.45, 0.18, "TidalPontoon"),
        _beam("boarding_ramp", "terminal_deck", (0.0, 2.35, 6.2, 0.0, 0.95, 8.8, 0.1, 1.15), GALV, 0.4, 0.55, "BoardingRamp"),
        _box("planter_socket", "terminal_deck", (5.4, 6.8, 2.55, 3.15, -5.6, -4.2), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
    ]

    jcu_parts = [
        _cyl("foundation_plinth", None, (0.0, 0.0, 0.0, 0.28, 8.4, 8.4), (0.72, 0.68, 0.58), 0.74, 0.05, "FoundationPlinth"),
    ]
    radius = 6.35
    for index in range(8):
        angle = 2.0 * math.pi * index / 8.0
        cx = radius * math.cos(angle)
        cz = radius * math.sin(angle)
        jcu_parts.append(_cyl(f"col_{index}", "foundation_plinth", (cx, cz, 0.28, 4.35, 0.32, 0.32), CREAM, 0.55, 0.05, "ColonnadeColumn"))
        angle_b = 2.0 * math.pi * ((index + 1) % 8) / 8.0
        nx = radius * math.cos(angle_b)
        nz = radius * math.sin(angle_b)
        jcu_parts.append(
            _beam(
                f"ring_{index}",
                f"col_{index}",
                (cx, 4.35, cz, nx, 4.35, nz, 0.18, 0.85),
                TIMBER,
                0.5,
                0.08,
                "ShadeRing",
            )
        )
    jcu_parts += [
        _box("entry_door_leaf_l", "foundation_plinth", (-1.45, -0.08, 0.28, 2.45, 7.55, 7.78), TIMBER, 0.5, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "foundation_plinth", (0.08, 1.45, 0.28, 2.45, 7.55, 7.78), TIMBER, 0.5, 0.08, "EntryDoor"),
        _cyl("courtyard_socket_n", "foundation_plinth", (0.0, 2.4, 0.28, 0.72, 1.15, 1.15), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
        _cyl("courtyard_socket_e", "foundation_plinth", (2.4, 0.0, 0.28, 0.72, 1.15, 1.15), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
        _cyl("courtyard_socket_s", "foundation_plinth", (0.0, -2.4, 0.28, 0.72, 1.15, 1.15), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
        _cyl("courtyard_socket_w", "foundation_plinth", (-2.4, 0.0, 0.28, 0.72, 1.15, 1.15), (0.40, 0.30, 0.22), 0.8, 0.04, "PlanterSocket"),
        _box("story_plaque", "foundation_plinth", (3.3, 4.4, 0.28, 1.25, 6.2, 7.1), CREAM, 0.55, 0.06, "StoryPlaque"),
        _cyl("chroma_roof", "foundation_plinth", (0.0, 0.0, 4.35, 5.25, 7.1, 7.1), (0.12, 0.34, 0.76), 0.28, 0.12, "ShadeRoof"),
        _cyl("chroma_court", "foundation_plinth", (0.0, 0.0, 0.28, 1.55, 2.6, 2.6), (0.76, 0.12, 0.14), 0.4, 0.08, "CourtBeacon"),
    ]

    pcec_parts = [
        _box("foundation_plinth", None, (-12.0, 12.0, 0.0, 0.45, -16.0, 16.0), (0.78, 0.74, 0.66), 0.72, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-9.5, 9.5, 0.45, 6.2, -13.5, 12.0), (0.70, 0.72, 0.74), 0.48, 0.12, "BuildingEnvelope"),
        _box("glass_long", "structural_shell", (9.35, 9.6, 1.2, 5.4, -10.5, 8.5), GLASS, 0.08, 0.14, "CurtainGlass"),
        _box("foyer_glass", "structural_shell", (-5.5, 5.5, 0.45, 5.2, 12.0, 15.2), GLASS, 0.08, 0.12, "FoyerGlazing"),
        _box("entry_door_leaf_l", "foyer_glass", (-2.2, -0.1, 0.45, 3.2, 14.95, 15.22), STEEL, 0.35, 0.45, "EntryDoor"),
        _box("entry_door_leaf_r", "foyer_glass", (0.1, 2.2, 0.45, 3.2, 14.95, 15.22), STEEL, 0.35, 0.45, "EntryDoor"),
        _box("roof_spine", "structural_shell", (-3.2, 3.2, 6.2, 6.7, -14.5, 13.5), STEEL, 0.38, 0.55, "RoofSpine"),
        _beam("wing_l", "roof_spine", (-2.2, 6.45, -12.0, -16.5, 12.4, 10.0, 0.32, 5.4), (0.33, 0.36, 0.40), 0.34, 0.62, "WingedRoof"),
        _beam("wing_r", "roof_spine", (2.2, 6.45, -12.0, 16.5, 12.4, 10.0, 0.32, 5.4), (0.22, 0.24, 0.28), 0.34, 0.62, "WingedRoof"),
        _box("planter_socket_l", "foundation_plinth", (-11.2, -9.6, 0.45, 1.1, 13.2, 14.8), (0.40, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
        _box("planter_socket_r", "foundation_plinth", (9.6, 11.2, 0.45, 1.1, 13.2, 14.8), (0.40, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
    ]

    bridge_parts = [
        _box("abutment_south", None, (-4.2, 4.2, 0.0, 3.55, -18.5, -14.2), CONCRETE, 0.8, 0.06, "Abutment"),
        _box("abutment_north", None, (-4.2, 4.2, 0.0, 3.55, 14.2, 18.5), CONCRETE, 0.8, 0.06, "Abutment"),
        _box("deck", "abutment_south", (-2.15, 2.15, 3.15, 3.6, -16.8, 16.8), (0.78, 0.70, 0.55), 0.55, 0.08, "BridgeDeck"),
        _box("rail_l", "deck", (-2.15, -1.85, 3.6, 4.45, -16.6, 16.6), WHITE, 0.4, 0.2, "Handrail"),
        _box("rail_r", "deck", (1.85, 2.15, 3.6, 4.45, -16.6, 16.6), WHITE, 0.4, 0.2, "Handrail"),
        _beam("arch_l_rise", "abutment_south", (-1.7, 3.5, -14.5, -6.4, 11.6, 0.0, 0.28, 0.42), WHITE, 0.32, 0.18, "InclinedArch"),
        _beam("arch_l_fall", "arch_l_rise", (-6.4, 11.6, 0.0, -1.7, 3.5, 14.5, 0.28, 0.42), WHITE, 0.32, 0.18, "InclinedArch"),
        _beam("arch_r_rise", "abutment_north", (1.7, 3.5, -14.5, 6.4, 11.6, 0.0, 0.28, 0.42), WHITE, 0.32, 0.18, "InclinedArch"),
        _beam("arch_r_fall", "arch_r_rise", (6.4, 11.6, 0.0, 1.7, 3.5, 14.5, 0.28, 0.42), WHITE, 0.32, 0.18, "InclinedArch"),
    ]
    for index, z0 in enumerate((-9.0, -3.0, 3.0, 9.0)):
        crown_x = -6.4 + (abs(z0) / 14.5) * 4.7
        bridge_parts.append(
            _beam(f"cable_l_{index}", "arch_l_rise", (-crown_x, 11.6 - abs(z0) * 0.35, z0, -1.9, 4.2, z0, 0.05, 0.05), STEEL, 0.3, 0.75, "StayCable")
        )
        bridge_parts.append(
            _beam(f"cable_r_{index}", "arch_r_rise", (crown_x, 11.6 - abs(z0) * 0.35, z0, 1.9, 4.2, z0, 0.05, 0.05), STEEL, 0.3, 0.75, "StayCable")
        )
    bridge_parts.append(
        _box("planter_socket", "abutment_north", (2.4, 3.6, 3.55, 4.05, 15.0, 16.2), (0.40, 0.32, 0.24), 0.8, 0.04, "PlanterSocket")
    )

    return [
        _model(
            slug="brisbane-convention-exhibition-centre",
            title="Brisbane Convention and Exhibition Centre",
            blurb="Grey Street convention hall with a saddle hyperbolic roof, glass plaza foyer, and separate sliding door leaves.",
            reference="Characteristic massing of the Grey Street BCEC pavilion: long hall and dipped hyperbolic roof. Not a survey BIM.",
            tint=(0.68, 0.70, 0.72),
            seed=10901,
            mass=42000.0,
            coat=0.06,
            lat=-27.4767,
            lon=153.0176,
            elev=8.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(140.0, 320.0),
            clips=["HyperbolicRoofSettle", *door_clips],
            triggers=civic,
            morphs=["NightWindowWarmGlow", "HyperbolicRoofFlex"],
            joints=[
                ("datum", None, 0.04, 6.0, 28000.0),
                ("door_l", 0, 0.9, 2.4, 90.0),
                ("door_r", 0, 0.9, 2.4, 90.0),
                ("roof", 0, 0.12, 8.0, 2400.0),
            ],
            parts=[
                _box("foundation_plinth", None, (-20.0, 20.0, 0.0, 0.4, -12.0, 14.0), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                _box("structural_shell", "foundation_plinth", (-18.5, 18.5, 0.4, 6.0, -10.2, 7.6), WHITE, 0.55, 0.06, "BuildingEnvelope"),
                _box("foyer_glass", "structural_shell", (-8.0, 8.0, 0.4, 5.5, 7.6, 12.6), GLASS, 0.08, 0.16, "FoyerGlazing"),
                _box("entry_door_leaf_l", "foyer_glass", (-3.3, -0.12, 0.4, 3.25, 12.35, 12.58), BRONZE, 0.38, 0.36, "SlidingDoor"),
                _box("entry_door_leaf_r", "foyer_glass", (0.12, 3.3, 0.4, 3.25, 12.35, 12.58), BRONZE, 0.38, 0.36, "SlidingDoor"),
                *bcec_roofs,
                _box("planter_socket_l", "foundation_plinth", (-18.2, -16.4, 0.4, 1.1, 10.4, 12.0), (0.42, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
                _box("planter_socket_r", "foundation_plinth", (16.4, 18.2, 0.4, 1.1, 10.4, 12.0), (0.42, 0.32, 0.24), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="south-bank-grand-arbour-brisbane",
            title="South Bank Grand Arbour Brisbane",
            blurb="Curving hot-pink galvanized ribbon on paired posts, with empty climber sockets and a hinged entry gate.",
            reference="Characteristic South Bank Grand Arbour: magenta steel ribbon and paired posts. Climbers are AREF sockets only, not baked organisms.",
            tint=PINK,
            seed=10902,
            mass=860.0,
            coat=0.12,
            lat=-27.4788,
            lon=153.0230,
            elev=6.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=1,
            hz=(220.0, 660.0),
            clips=["RibbonSway", *door_clips],
            triggers=civic + ["trigger_climber_socket_inspect"],
            morphs=["RibbonSwayFlex", "NightWindowWarmGlow"],
            joints=[
                ("datum", None, 0.05, 4.0, 400.0),
                ("gate_l", 0, 1.2, 1.6, 18.0),
                ("gate_r", 0, 1.2, 1.6, 18.0),
                ("ribbon", 0, 0.25, 6.0, 120.0),
            ],
            parts=arbour_parts,
        ),
        _model(
            slug="qut-gardens-point-stem-hub",
            title="QUT Gardens Point STEM hub",
            blurb="Science and engineering atrium with a glass tower and five copper solar fins.",
            reference="Characteristic Gardens Point STEM massing: solar-fin atrium checked against a solar setback envelope. Not a campus survey.",
            tint=(0.78, 0.76, 0.70),
            seed=10903,
            mass=18000.0,
            coat=0.1,
            lat=-27.4774,
            lon=153.0280,
            elev=12.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=True,
            storeys=6,
            hz=(180.0, 480.0),
            clips=["SolarFinTrack", *door_clips],
            triggers=civic,
            morphs=["NightWindowWarmGlow", "SolarFinDrift"],
            joints=[
                ("datum", None, 0.04, 4.0, 12000.0),
                ("door_l", 0, 1.1, 1.8, 40.0),
                ("door_r", 0, 1.1, 1.8, 40.0),
                ("fin", 0, 0.28, 6.0, 80.0),
            ],
            parts=qut_parts,
        ),
        _model(
            slug="brisbane-tc-beirne-startup-precinct",
            title="TC Beirne startup precinct",
            blurb="Fortitude Valley heritage brick chamber with a terracotta cornice, cream string courses, and timber doors.",
            reference="Characteristic massing of the heritage TC Beirne commercial chamber in Fortitude Valley. Public building, not a residence.",
            tint=BRICK,
            seed=10904,
            mass=14000.0,
            coat=0.02,
            lat=-27.4572,
            lon=153.0362,
            elev=14.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=4,
            hz=(110.0, 280.0),
            clips=["HeritageDoorSwing", *door_clips],
            triggers=civic,
            morphs=["NightWindowWarmGlow", "CorniceSettle"],
            joints=[
                ("datum", None, 0.04, 3.0, 9000.0),
                ("door_l", 0, 1.15, 1.8, 35.0),
                ("door_r", 0, 1.15, 1.8, 35.0),
            ],
            parts=beirne_parts,
        ),
        _model(
            slug="griffith-gold-coast-knowledge-building",
            title="Griffith Gold Coast knowledge building",
            blurb="Low subtropical pavilion with a deep timber soffit and stacked horizontal brise-soleil blades.",
            reference="Characteristic Gold Coast campus knowledge pavilion: white blades over a glass front. Not a measured campus block.",
            tint=(0.90, 0.88, 0.80),
            seed=10905,
            mass=9200.0,
            coat=0.05,
            lat=-27.9628,
            lon=153.3812,
            elev=10.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(200.0, 540.0),
            clips=["BriseSoleilTrack", *door_clips],
            triggers=civic,
            morphs=["NightWindowWarmGlow", "LouvreDrift"],
            joints=[
                ("datum", None, 0.05, 3.0, 5000.0),
                ("door_l", 0, 1.05, 1.6, 30.0),
                ("door_r", 0, 1.05, 1.6, 30.0),
                ("louvre", 0, 0.2, 2.4, 40.0),
            ],
            parts=griffith_parts,
        ),
        _model(
            slug="cairns-convention-centre",
            title="Cairns Convention Centre",
            blurb="Tropical convention hall under a pleated timber-and-steel roof, with a glass foyer and separate door leaves.",
            reference="Characteristic Cairns Convention Centre massing: wide hall and alternating timber roof pleats. Not a survey BIM.",
            tint=TIMBER,
            seed=10906,
            mass=28000.0,
            coat=0.04,
            lat=-16.9192,
            lon=145.7778,
            elev=5.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(130.0, 390.0),
            clips=["PleatRoofSettle", *door_clips],
            triggers=civic,
            morphs=["NightWindowWarmGlow", "PleatFlex"],
            joints=[
                ("datum", None, 0.04, 5.0, 18000.0),
                ("door_l", 0, 1.0, 2.0, 50.0),
                ("door_r", 0, 1.0, 2.0, 50.0),
                ("roof", 0, 0.1, 6.0, 1600.0),
            ],
            parts=cairns_parts,
        ),
        _model(
            slug="cairns-reef-fleet-terminal-wharf",
            title="Cairns Reef Fleet terminal wharf",
            blurb="Trinity Inlet passenger terminal on piles, with a hinged boarding ramp and a separate tidal pontoon.",
            reference="Characteristic Reef Fleet terminal: white canopy, aqua fascia, and an articulated boarding pontoon. No water surface is baked.",
            tint=WHITE,
            seed=10907,
            mass=6400.0,
            coat=0.08,
            lat=-16.9186,
            lon=145.7796,
            elev=3.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=1,
            hz=(90.0, 240.0),
            clips=["TidalBoardingPontoon", "BoardingRampHinge", *door_clips],
            triggers=civic + ["trigger_tidal_boarding_pontoon"],
            morphs=["PontoonTideRise", "NightWindowWarmGlow"],
            joints=[
                ("datum", None, 0.04, 3.0, 4000.0),
                ("ramp", 0, 0.45, 3.2, 180.0),
                ("pontoon", 1, 0.35, 4.0, 900.0),
                ("door_l", 0, 1.0, 1.6, 30.0),
            ],
            parts=wharf_parts,
        ),
        _model(
            slug="jcu-cairns-tropical-research-hub",
            title="JCU Cairns tropical research hub",
            blurb="Smithfield circular colonnade and timber shade ring around an open courtyard of empty AREF sockets.",
            reference="Characteristic Smithfield research colonnade. Courtyard sockets are poiesis planting references, not baked flora.",
            tint=CREAM,
            seed=10908,
            mass=7200.0,
            coat=0.03,
            lat=-16.8158,
            lon=145.6860,
            elev=28.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=1,
            hz=(160.0, 420.0),
            clips=["ColonnadeShadeSettle", *door_clips],
            triggers=civic + ["trigger_courtyard_socket_inspect"],
            morphs=["ShadeRingFlex", "NightWindowWarmGlow"],
            joints=[
                ("datum", None, 0.04, 3.0, 4000.0),
                ("door_l", 0, 1.05, 1.5, 28.0),
                ("door_r", 0, 1.05, 1.5, 28.0),
                ("ring", 0, 0.18, 4.0, 200.0),
            ],
            parts=jcu_parts,
        ),
        _model(
            slug="perth-convention-exhibition-centre",
            title="Perth Convention and Exhibition Centre",
            blurb="Mounts Bay Road hall under two rising steel wings, with a glass foyer and separate door leaves.",
            reference="Characteristic PCEC massing: long hall and cantilevered winged steel roof. Not a survey BIM.",
            tint=(0.45, 0.48, 0.52),
            seed=10909,
            mass=36000.0,
            coat=0.14,
            lat=-31.9568,
            lon=115.8538,
            elev=6.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=3,
            hz=(100.0, 300.0),
            clips=["WingRoofSettle", *door_clips],
            triggers=civic,
            morphs=["NightWindowWarmGlow", "WingRoofFlex"],
            joints=[
                ("datum", None, 0.04, 8.0, 22000.0),
                ("door_l", 0, 1.0, 2.2, 70.0),
                ("door_r", 0, 1.0, 2.2, 70.0),
                ("wing_l", 0, 0.12, 10.0, 1800.0),
                ("wing_r", 0, 0.12, 10.0, 1800.0),
            ],
            parts=pcec_parts,
        ),
        _model(
            slug="elizabeth-quay-footbridge-perth",
            title="Elizabeth Quay footbridge Perth",
            blurb="Swan River footbridge with twin outward-leaning arches, stay cables, and a timber deck on concrete abutments.",
            reference="Characteristic Elizabeth Quay twin-inclined-arch footbridge. Service reading opens 2016. No water surface is baked.",
            tint=WHITE,
            seed=10910,
            mass=4800.0,
            coat=0.16,
            lat=-31.9576,
            lon=115.8578,
            elev=4.0,
            epoch_from=2016,
            epoch_to=2026,
            valid_note="2016-01",
            portals=False,
            setback=False,
            storeys=1,
            hz=(80.0, 220.0),
            clips=["ArchSway", "CableHum", "DeckSettle"],
            triggers=[
                "trigger_span_enter",
                "trig_story_capsule_anchor",
                "trig_inspect_stewardship_charter",
                "trigger_dusk_architectural_lighting",
                "trigger_steward_charter_inspect",
            ],
            morphs=["ArchSwayFlex", "DeckLoadSag"],
            joints=[
                ("datum", None, 0.04, 8.0, 2800.0),
                ("arch_l", 0, 0.18, 8.0, 400.0),
                ("arch_r", 0, 0.18, 8.0, 400.0),
                ("deck", 0, 0.08, 6.0, 600.0),
            ],
            parts=bridge_parts,
        ),
    ]

def n(value: float) -> str:
    text = f"{float(value):.4f}"
    if text == "-0.0000":
        return "0.0000"
    return text


def _beam_rings(geom, bulge_frac: float = 0.0) -> list:
    """16-point elliptical tube. Horizontal arches bow upward; ends flare 18%."""
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    raw_dx, raw_dy, raw_dz = (x1 - x0), (y1 - y0), (z1 - z0)
    length = math.sqrt(raw_dx * raw_dx + raw_dy * raw_dy + raw_dz * raw_dz)
    if length < 1e-4:
        length = 1e-4
    tx, ty, tz = raw_dx / length, raw_dy / length, raw_dz / length
    ux, uy, uz = (0.0, 1.0, 0.0) if abs(ty) < 0.92 else (1.0, 0.0, 0.0)
    sx = ty * uz - tz * uy
    sy = tz * ux - tx * uz
    sz = tx * uy - ty * ux
    sl = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
    sx, sy, sz = sx / sl, sy / sl, sz / sl
    bx = sy * tz - sz * ty
    by = sz * tx - sx * tz
    bz = sx * ty - sy * tx
    lx, ly, lz = -ty * tx, 1.0 - ty * ty, -ty * tz
    ll = math.sqrt(lx * lx + ly * ly + lz * lz) or 1.0
    lx, ly, lz = lx / ll, ly / ll, lz / ll
    bulge = length * bulge_frac if abs(raw_dy) / length < 0.82 else 0.0
    rings = []
    for t, collar in ((0.0, 1.18), (0.18, 1.0), (0.82, 1.0), (1.0, 1.18)):
        lift = bulge * math.sin(math.pi * t)
        cx = x0 + raw_dx * t + lx * lift
        cy = y0 + raw_dy * t + ly * lift
        cz = z0 + raw_dz * t + lz * lift
        ring = []
        for i in range(16):
            ang = 2.0 * math.pi * i / 16.0
            su = math.cos(ang) * collar
            sb = math.sin(ang) * collar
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


def _super_rect(x0, x1, y, z0, z1, k=16, exponent=3.5):
    cx = (x0 + x1) * 0.5
    cz = (z0 + z1) * 0.5
    rx = max(abs(x1 - x0) * 0.5, 1e-4)
    rz = max(abs(z1 - z0) * 0.5, 1e-4)
    ring = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        c = math.cos(ang)
        s = math.sin(ang)
        ex = math.copysign(abs(c) ** (2.0 / exponent), c)
        ez = math.copysign(abs(s) ** (2.0 / exponent), s)
        ring.append([cx + rx * ex, y, cz + rz * ez])
    return ring


def _scaled_xz(x0, x1, z0, z1, scale):
    cx = (x0 + x1) * 0.5
    cz = (z0 + z1) * 0.5
    hx = abs(x1 - x0) * 0.5 * scale
    hz = abs(z1 - z0) * 0.5 * scale
    return cx - hx, cx + hx, cz - hz, cz + hz


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        span = min(abs(x1 - x0), abs(z1 - z0))
        height = abs(y1 - y0)
        collar = span < 1.8 and height > max(0.35, span * 1.4)
        scales = (1.18, 1.0, 1.0, 1.18) if collar else (0.985, 1.0, 1.0, 0.985)
        exponent = 2.4 if span < 0.7 else 3.6
        rings = []
        for i, scale in enumerate(scales):
            y = y0 + (y1 - y0) * (i / 3.0)
            sx0, sx1, sz0, sz1 = _scaled_xz(x0, x1, z0, z1, scale)
            rings.append(_super_rect(sx0, sx1, y, sz0, sz1, 16, exponent))
        return rings
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        count = 20
        ts = (0.0, 0.18, 0.55, 0.82, 1.0)
        dome = r0 > r1 * 2.2
        rings = []
        for t in ts:
            y = y0 + (y1 - y0) * t
            if dome:
                radius = r1 + (r0 - r1) * math.sqrt(max(0.0, 1.0 - t * t))
            else:
                radius = r0 + (r1 - r0) * t
            if t <= 0.02 or t >= 0.98:
                radius *= 1.16
            ring = []
            for k in range(count):
                angle = 2.0 * math.pi * k / count
                ring.append([cx + radius * math.cos(angle), y, cz + radius * math.sin(angle)])
            rings.append(ring)
        return rings
    if kind == "beam":
        semantic = str(part[7])
        frac = 0.18 if any(tok in semantic for tok in ("Arch", "Ribbon", "Pink")) else 0.0
        return _beam_rings(geom, frac)
    cx, cz, radius, half_w = geom
    xs = [cx - half_w, cx - half_w * 0.35, cx + half_w * 0.35, cx + half_w]
    scales = [1.12, 1.0, 1.0, 1.12]
    rings = []
    count = 16
    for x, scale in zip(xs, scales):
        ring = []
        radial = max(radius * scale, 1e-4)
        lift = max(0.0, radial - radius)
        for k in range(count):
            angle = 2.0 * math.pi * k / count
            y = radius + lift + radial * math.sin(angle)
            ring.append([x, y, cz + radial * math.cos(angle)])
        rings.append(ring)
    return rings


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    saved_parts = model["parts"]
    planned, sockets, notes = contact_kit.plan_contacts(saved_parts, sections_for)
    if notes:
        print(f"contacts {slug}: {len(notes)}", flush=True)
        for line in notes[:24]:
            print(f"  {line}", flush=True)
        extra = len(notes) - 24
        if extra > 0:
            print(f"  ... {extra} more", flush=True)
    model["parts"] = planned
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-09 made-world artefact. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh. Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        "",
    ]
    if model["portals"]:
        area = max(40.0, width * length)
        lines.append(
            'let portals = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {'
            f"footprint_area_m2:{n(area)},storeys:{int(model['storeys'])},window_wall_ratio:0.34"
            "});"
        )
    if model["setback"]:
        lines.append(
            'let solar_envelope = capability.invoke("qualia.urbanism.solve_solar_setback_envelope_and_form_code", {'
            "lot_area_m2:960.0,boundary_setback_m:3.0,winter_solar_alt_deg:31.0,max_far:3.2"
            "});"
        )
    lines.append("")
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
        f"    side: 512, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.004,",
        "    bands: [8, 3], band_strength: 0.32, roughness: 0.45, metallic: 0.0800",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.42, metallic: 0.0800, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f'iri:"{entity}#{name}",world_position_m:[0.0,{n(index * 0.15)},0.0],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    for morph_index, morph in enumerate(model["morphs"]):
        delta = -0.012 if morph_index else 0.01
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0,{n(delta * 0.5)},0.004]}}]"
            "}"
        )
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_compact = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 0.92)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.01, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_heavy = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 1.08)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.008, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchor = model["joints"][min(1, len(model["joints"]) - 1)][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://qualia.poiesis.org/ontology#CivicTrigger",'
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
        f"        {{ mesh: pheno_compact.mesh, mass_kg: {n(model['mass'] * 0.92)} }},",
        f"        {{ mesh: pheno_heavy.mesh, mass_kg: {n(model['mass'] * 1.08)} }}",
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
        f'        graph_iri: "{entity}#socket_entry_threshold_socket_planting",',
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
            f'name:"{clip}",start_time:{n(index * 0.15)},end_time:{n(1.2 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.08 + index * 0.01)},0.0],transition:\"sine\""
            "}"
        )
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        '        { id: "datum", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.4, inv_mass: 0.0 },',
        '        { id: "mechanism", position: [0.0, 1.0, 0.4], velocity: [0.0, 0.0, 0.05], radius: 0.3, inv_mass: 0.02 }',
        "    ],",
        "    area_override: { bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 80.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.4, 0.0, 0.1] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.6, value: [0.0, 0.25, 0.0] },",
        "        { time: 1.2, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 0.2, 0.0], target: [0.4, 0.9, 0.6], pole: [0.0, 1.4, 0.2], upper_length: 0.55, lower_length: 0.5",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.01, 0.05], curr_rotation: [0.0, 0.0436, 0.0, 0.9990], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 900, max_error: 0.08 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 320, max_error: 0.16 });',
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
        'let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        "    strokes: [",
        '        { op: "raise", x: 8.0, y: 8.0, radius: 4.0, strength: 0.06, falloff: "gaussian" },',
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-4.0, 0.0, -4.0], voxel_size: 2.0, grid_dims: [4, 4, 4], epoch_s: 1554076800.0,",
        "    sources: [{ position: [0.0, 1.5, 0.5], e_amplitude: [3.0, 2.4, 1.6], wavelength_nm: 555.0, phase: 0.0, stokes: [0.08, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 1.0, 0.0], dipole_moment: [0.01, 0.02, 0.01], carrier_hz: 900000000.0, potential_v: 24.0, label: "civic_service_bus" }],',
        f'    constitutive: {{ epsilon_r: 5.2, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "made_world_civic_shell", label: "{slug} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.2 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.18 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1800, amplitude: 0.1 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 900.0, q: 0.7, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.75, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 },",
        "        { audio: tone_high, gain: 0.3, offset_seconds: 0.02, fade_in_seconds: 0.0, fade_out_seconds: 0.02 }",
        "    ],",
        "    master_gain: 0.6",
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
    text = "\n".join(lines) + "\n"
    model["parts"] = saved_parts
    return contact_kit.inject_contact_sockets(text, sockets)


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
        grounded_datum_y_m: terrain_y,
        mechanism_state: "rest",
        epoch_year: clamp(epoch_year, {float(model["epoch_from"])}, {float(model["epoch_to"])}),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, load_01: f64) {{
    let two_pi = 6.283185307179586;
    let pulse = 0.5 + 0.5 * math.sin(two_pi * 0.3 * time_s);
    return {{
        mechanism_pulse: pulse,
        morph_primary: clamp(load_01, 0.0, 1.0),
        clip_motion: clamp(speed_ms, 0.0, 12.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_gate = if distance_m < 18.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity: near_gate,
        named_triggers: "{triggers}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, daylight_01: f64) {{
    return {{
        macro_id: macro_id,
        lamp_emissive: 1.0 - clamp(daylight_01, 0.0, 1.0),
        epoch_blend: clamp(daylight_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "prop_structure",
        load_01: clamp(load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} grounded at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, {float(model["epoch_from"])});
let sample_tick = on_tick(0.0, 1.0, 0.2);
let sample_trigger = on_trigger(1.0, 8.0);
let sample_macro = on_macro(1.0, 0.4);
let sample_summary = summarize_observation(0.3, 4.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    title = model["title"]
    sockets = "\n".join(
        f"    poiesis:hasSocket <{entity}#{name}> ;" for name in ("socket_entry_threshold", "socket_story_plaque", "socket_planting_aref")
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

<{entity}> a poiesis:CivicStructure ;
    dct:title "{title}" ;
    poiesis:hasPlantingSocket <{entity}#socket-planting-aref> ;
    poiesis:hasStockingSocket <{entity}#socket-stocking-aref> ;
{sockets}
    poiesis:curbMassKg "{model["mass"]}"^^xsd:decimal ;
    poiesis:groundContact "plinth_or_tyre_y_0" ;
    poiesis:epochFrom {model["epoch_from"]} ;
    poiesis:epochTo {model["epoch_to"]} .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#StructureShape> a sh:NodeShape ;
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
    plenum = scaffold.render_plenum_manifest(slug, "made_world", "prop_structure", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"]))
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 3)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.4, "looping": True, "stride_m": 0.0}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 16.0, "kind": "civic_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:EnterablePortal", "id": "socket_entry_threshold", "max_concurrent": 8},
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "max_concurrent": 4},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 2},
        {"affordance_iri": "poiesis:StoryCapsule", "id": "socket_story_plaque", "max_concurrent": 1},
    ]
    clock = {"valid_from_year": model["epoch_from"], "valid_to_year": model["epoch_to"]}
    if model.get("valid_note"):
        clock["valid_from"] = model["valid_note"]
    plenum["persistence_provenance"]["historical_epoch_clock"] = clock
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone made-world model (`{model["slug"]}`), one directory, one artefact.

{model["blurb"]}

{model["reference"]}

Authored geometric interpretation. Basal contact on y = 0.0 m, +Y up, +Z forward. Manufactured parts only. Planting and stocking sockets are `poiesis:hasPlantingSocket` and `poiesis:hasStockingSocket` references; this folder does not bake organisms or natural terrain.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. REQ-CIVICS-001 keeps government civic readings distinct from people-led civics. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    text = scaffold.render_manifest_yaml(model["slug"], "made_world", model["title"])
    return text.replace("fiction: false", "fiction: true", 1)


def write_sources(model: dict) -> Path:
    slug = model["slug"]
    root = POIESIS / slug
    if root.exists():
        # Only continue when this generator already owns the tree (synth.project packet mark).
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
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args)>1 else ''}")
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
    run_dir = RUNS / f"tw09-{slug}-{stamp}"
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
        timeout=420,
    )
    install_export(model, export_dir, hmc)
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-09 interstate venue repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in interstate_models() if not selected or model["slug"] in selected]
    if len(models) != (len(selected) or 10):
        print("unknown slug in --only")
        return 1
    failures = []
    for model in models:
        print(f"== {model['slug']}", flush=True)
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
