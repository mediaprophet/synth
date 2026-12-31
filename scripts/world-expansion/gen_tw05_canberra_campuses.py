#!/usr/bin/env python3
"""TW-05: five standalone Canberra campus buildings, one directory each.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Emits authored CAD into C:\\github\\poiesis\\<slug>\\ and, with --produce,
seals it through synth.exe 0.0.41.23. Scratch outputs stay under
target-prod\\runs\\<stamp> and are copied into each standalone directory.
Does not touch forbidden trees, does not commit, and does not bake organisms.
"""
from __future__ import annotations

import argparse
import json
import math
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import hmc_v2_scaffold as scaffold  # noqa: E402
from gen_tw04_parliamentary import repair_pass4_vibe  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")

CREAM = (0.78, 0.64, 0.46, 1.0)
BRICK = (0.62, 0.34, 0.24, 1.0)
TIMBER = (0.55, 0.34, 0.18, 1.0)
TIMBER_DARK = (0.36, 0.22, 0.12, 1.0)
STONE = (0.62, 0.60, 0.54, 1.0)
LIMESTONE = (0.84, 0.80, 0.72, 1.0)
CONCRETE = (0.70, 0.68, 0.64, 1.0)
CHARCOAL = (0.16, 0.17, 0.18, 1.0)
STEEL = (0.74, 0.76, 0.78, 1.0)
GLASS = (0.22, 0.42, 0.52, 1.0)
GLASS_DEEP = (0.12, 0.28, 0.40, 1.0)
AWNING = (0.20, 0.22, 0.24, 1.0)
DOOR = (0.28, 0.16, 0.10, 1.0)
PLAQUE = (0.55, 0.50, 0.40, 1.0)
PLANTER = (0.45, 0.32, 0.24, 1.0)
DARK_FLOOR = (0.18, 0.16, 0.14, 1.0)
BIKE = (0.25, 0.28, 0.30, 1.0)
ADFA_BRICK = (0.50, 0.22, 0.18, 1.0)


@dataclass
class Part:
    key: str
    parent: str | None
    semantic: str
    color: tuple[float, float, float, float]
    rough: float
    metal: float
    box: tuple[float, float, float, float, float, float]


def add(parts: list[Part], key, parent, semantic, color, rough, metal, box) -> None:
    x0, y0, z0, x1, y1, z1 = box
    if x1 <= x0 or y1 <= y0 or z1 <= z0:
        raise SystemExit(f"degenerate box {key}: {box}")
    parts.append(Part(key, parent, semantic, color, rough, metal, (x0, y0, z0, x1, y1, z1)))


def aabb_of(parts: list[Part]) -> tuple[list[float], list[float]]:
    xs0, ys0, zs0, xs1, ys1, zs1 = [], [], [], [], [], []
    for part in parts:
        x0, y0, z0, x1, y1, z1 = part.box
        xs0.append(x0)
        ys0.append(y0)
        zs0.append(z0)
        xs1.append(x1)
        ys1.append(y1)
        zs1.append(z1)
    return [min(xs0), min(ys0), min(zs0)], [max(xs1), max(ys1), max(zs1)]


def build_emc() -> tuple[list[Part], dict]:
    """Low streetfront hospitality hall, projecting awning, side locker wing."""
    p: list[Part] = []
    add(p, "foundation_plinth", None, "made:FoundationPlinth#foundation_plinth", STONE, 0.86, 0.04,
        (-12.4, 0.0, -7.4, 12.4, 0.42, 8.4))
    add(p, "interior_floor", "foundation_plinth", "made:InteriorFloor#interior_floor", DARK_FLOOR, 0.7, 0.05,
        (-10.4, 0.42, -5.4, 10.4, 0.58, 5.2))
    add(p, "wall_left", "foundation_plinth", "made:BuildingEnvelope#wall_left", CREAM, 0.72, 0.04,
        (-11.2, 0.42, -6.2, -10.4, 7.2, 6.2))
    add(p, "wall_right", "foundation_plinth", "made:BuildingEnvelope#wall_right", CREAM, 0.72, 0.04,
        (10.4, 0.42, -6.2, 11.2, 7.2, 6.2))
    add(p, "wall_back", "foundation_plinth", "made:BuildingEnvelope#wall_back", CREAM, 0.72, 0.04,
        (-11.2, 0.42, -6.2, 11.2, 7.2, -5.4))
    add(p, "wall_front_l", "foundation_plinth", "made:BuildingEnvelope#wall_front_l", CREAM, 0.72, 0.04,
        (-11.2, 0.42, 5.4, -1.45, 7.2, 6.2))
    add(p, "wall_front_r", "foundation_plinth", "made:BuildingEnvelope#wall_front_r", CREAM, 0.72, 0.04,
        (1.45, 0.42, 5.4, 11.2, 7.2, 6.2))
    add(p, "wall_front_lintel", "foundation_plinth", "made:BuildingEnvelope#wall_front_lintel", CREAM, 0.72, 0.04,
        (-1.45, 2.95, 5.4, 1.45, 7.2, 6.2))
    add(p, "entry_door_leaf_l", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_l", DOOR, 0.5, 0.08,
        (-1.38, 0.46, 5.55, -0.06, 2.85, 5.68))
    add(p, "entry_door_leaf_r", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_r", DOOR, 0.5, 0.08,
        (0.06, 0.46, 5.55, 1.38, 2.85, 5.68))
    add(p, "transom_glass", "wall_front_lintel", "made:Window#transom_glass", GLASS, 0.12, 0.22,
        (-1.3, 2.95, 5.85, 1.3, 3.55, 6.02))
    add(p, "street_awning", "foundation_plinth", "made:Awning#street_awning", AWNING, 0.55, 0.35,
        (-12.2, 3.25, 6.15, 12.2, 3.48, 9.6))
    add(p, "entry_steps", "foundation_plinth", "made:EntrySteps#entry_steps", STONE, 0.84, 0.04,
        (-2.4, 0.0, 6.15, 2.4, 0.42, 8.6))
    add(p, "locker_bay", "foundation_plinth", "made:LockerBay#locker_bay", BRICK, 0.7, 0.06,
        (-17.6, 0.0, -2.2, -11.2, 3.35, 5.4))
    add(p, "locker_door", "locker_bay", "made:EntryDoor#locker_door", CHARCOAL, 0.48, 0.2,
        (-14.2, 0.15, 5.35, -12.4, 2.55, 5.5))
    add(p, "noticeboard_l", "wall_front_l", "made:Noticeboard#noticeboard_l", PLAQUE, 0.6, 0.12,
        (-6.4, 1.35, 6.18, -3.2, 2.55, 6.32))
    add(p, "noticeboard_r", "wall_front_r", "made:Noticeboard#noticeboard_r", PLAQUE, 0.6, 0.12,
        (3.2, 1.35, 6.18, 6.4, 2.55, 6.32))
    add(p, "window_l", "wall_front_l", "made:Window#window_l", GLASS, 0.1, 0.2,
        (-8.6, 4.15, 6.12, -2.4, 6.15, 6.28))
    add(p, "window_r", "wall_front_r", "made:Window#window_r", GLASS, 0.1, 0.2,
        (2.4, 4.15, 6.12, 8.6, 6.15, 6.28))
    add(p, "roof_canopy", "wall_front_lintel", "made:RoofCanopy#roof_canopy", CHARCOAL, 0.5, 0.32,
        (-11.6, 7.15, -6.6, 11.6, 7.55, 6.6))
    add(p, "breakfast_lantern", "roof_canopy", "made:RoofCanopy#breakfast_lantern", GLASS_DEEP, 0.16, 0.28,
        (-1.6, 7.5, -1.4, 1.6, 9.15, 1.4))
    add(p, "louvre_blade_0", "street_awning", "made:Louvre#louvre_blade_0", STEEL, 0.4, 0.55,
        (-10.5, 3.55, 7.2, -7.2, 3.68, 8.8))
    add(p, "louvre_blade_1", "louvre_blade_0", "made:Louvre#louvre_blade_1", STEEL, 0.4, 0.55,
        (-2.0, 3.55, 7.2, 2.0, 3.68, 8.8))
    add(p, "louvre_blade_2", "louvre_blade_0", "made:Louvre#louvre_blade_2", STEEL, 0.4, 0.55,
        (7.2, 3.55, 7.2, 10.5, 3.68, 8.8))
    add(p, "planter_socket_l", "entry_steps", "made:PlanterSocket#planter_socket_l", PLANTER, 0.75, 0.05,
        (-3.3, 0.42, 6.7, -2.5, 1.05, 7.5))
    add(p, "planter_socket_r", "entry_steps", "made:PlanterSocket#planter_socket_r", PLANTER, 0.75, 0.05,
        (2.5, 0.42, 6.7, 3.3, 1.05, 7.5))
    add(p, "bicycle_bay", "foundation_plinth", "made:BicycleBay#bicycle_bay", BIKE, 0.6, 0.25,
        (7.2, 0.02, 6.6, 11.6, 0.1, 9.2))
    add(p, "story_plaque", "wall_front_r", "made:StoryPlaque#story_plaque", PLAQUE, 0.45, 0.2,
        (7.4, 1.2, 6.18, 9.2, 2.15, 6.34))
    meta = dict(
        title="Canberra Early Morning Centre",
        blurb="Low Northbourne streetfront hospitality hall with a deep awning, side locker bay, breakfast lantern, and a recessed double-door foyer.",
        mass=186000.0,
        storeys=2,
        footprint=420.0,
        tint=(0.72, 0.58, 0.42),
        freq=196.0,
        extra_clip="breakfast_hall_open",
        latlon=(-35.278, 149.130),
        door_l=(-1.38, 1.65, 5.62),
        door_r=(1.38, 1.65, 5.62),
        louvre=(0.0, 3.6, 8.0),
        shell=(0.0, 3.6, 0.0),
    )
    return p, meta


def build_hanna() -> tuple[list[Part], dict]:
    """Tall glass-and-steel seminar atrium with a projecting glazed bay."""
    p: list[Part] = []
    add(p, "foundation_plinth", None, "made:FoundationPlinth#foundation_plinth", CONCRETE, 0.8, 0.08,
        (-16.2, 0.0, -9.2, 16.2, 0.35, 12.2))
    add(p, "interior_floor", "foundation_plinth", "made:InteriorFloor#interior_floor", DARK_FLOOR, 0.65, 0.08,
        (-14.6, 0.35, -7.6, 14.6, 0.5, 7.4))
    add(p, "wall_left", "foundation_plinth", "made:BuildingEnvelope#wall_left", GLASS, 0.12, 0.28,
        (-15.2, 0.35, -8.0, -14.85, 16.2, 8.0))
    add(p, "wall_right", "foundation_plinth", "made:BuildingEnvelope#wall_right", GLASS, 0.12, 0.28,
        (14.85, 0.35, -8.0, 15.2, 16.2, 8.0))
    add(p, "wall_back", "foundation_plinth", "made:BuildingEnvelope#wall_back", GLASS_DEEP, 0.14, 0.26,
        (-15.2, 0.35, -8.0, 15.2, 16.2, -7.55))
    add(p, "wall_front_l", "foundation_plinth", "made:BuildingEnvelope#wall_front_l", GLASS, 0.12, 0.28,
        (-15.2, 0.35, 7.55, -1.6, 16.2, 8.0))
    add(p, "wall_front_r", "foundation_plinth", "made:BuildingEnvelope#wall_front_r", GLASS, 0.12, 0.28,
        (1.6, 0.35, 7.55, 15.2, 16.2, 8.0))
    add(p, "wall_front_lintel", "foundation_plinth", "made:BuildingEnvelope#wall_front_lintel", STEEL, 0.35, 0.7,
        (-1.6, 3.15, 7.55, 1.6, 16.2, 8.05))
    add(p, "entry_door_leaf_l", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_l", CHARCOAL, 0.35, 0.45,
        (-1.5, 0.4, 7.62, -0.06, 3.05, 7.74))
    add(p, "entry_door_leaf_r", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_r", CHARCOAL, 0.35, 0.45,
        (0.06, 0.4, 7.62, 1.5, 3.05, 7.74))
    add(p, "atrium_floor", "interior_floor", "made:AtriumBay#atrium_floor", CONCRETE, 0.55, 0.12,
        (-5.2, 0.35, 8.0, 5.2, 0.52, 11.4))
    add(p, "atrium_left", "atrium_floor", "made:AtriumBay#atrium_left", GLASS, 0.1, 0.3,
        (-5.2, 0.5, 8.0, -4.9, 11.6, 11.5))
    add(p, "atrium_right", "atrium_floor", "made:AtriumBay#atrium_right", GLASS, 0.1, 0.3,
        (4.9, 0.5, 8.0, 5.2, 11.6, 11.5))
    add(p, "atrium_roof", "atrium_left", "made:AtriumBay#atrium_roof", STEEL, 0.32, 0.72,
        (-5.4, 11.5, 7.8, 5.4, 11.85, 11.7))
    for i, x in enumerate((-12.0, -7.2, -2.6, 2.6, 7.2, 12.0)):
        parent = "wall_front_l" if i == 0 else "fin_0"
        add(p, f"fin_{i}", parent, f"made:Fin#fin_{i}", STEEL, 0.32, 0.75,
            (x - 0.1, 0.4, 8.0, x + 0.1, 16.15, 8.55))
    for i, y in enumerate((4.3, 8.3, 12.3)):
        parent = "fin_0" if i == 0 else "spandrel_0"
        add(p, f"spandrel_{i}", parent, f"made:Spandrel#spandrel_{i}", STEEL, 0.3, 0.7,
            (-15.0, y, 7.95, 15.0, y + 0.28, 8.15))
    add(p, "floor_plate_1", "interior_floor", "made:InteriorFloor#floor_plate_1", CONCRETE, 0.6, 0.1,
        (-14.2, 4.15, -7.2, 14.2, 4.35, 7.2))
    add(p, "floor_plate_2", "interior_floor", "made:InteriorFloor#floor_plate_2", CONCRETE, 0.6, 0.1,
        (-14.2, 8.15, -7.2, 14.2, 8.35, 7.2))
    add(p, "floor_plate_3", "interior_floor", "made:InteriorFloor#floor_plate_3", CONCRETE, 0.6, 0.1,
        (-14.2, 12.15, -7.2, 14.2, 12.35, 7.2))
    add(p, "roof_canopy", "spandrel_0", "made:RoofCanopy#roof_canopy", STEEL, 0.34, 0.68,
        (-15.6, 16.15, -8.4, 15.6, 16.5, 8.4))
    add(p, "roof_screen", "roof_canopy", "made:RoofCanopy#roof_screen", STEEL, 0.4, 0.6,
        (-4.2, 16.5, -2.2, 4.2, 18.4, 2.2))
    add(p, "louvre_blade_0", "roof_canopy", "made:Louvre#louvre_blade_0", STEEL, 0.35, 0.6,
        (-12.0, 15.55, 6.4, -4.0, 15.7, 7.4))
    add(p, "louvre_blade_1", "louvre_blade_0", "made:Louvre#louvre_blade_1", STEEL, 0.35, 0.6,
        (-1.5, 15.55, 6.4, 1.5, 15.7, 7.4))
    add(p, "louvre_blade_2", "louvre_blade_0", "made:Louvre#louvre_blade_2", STEEL, 0.35, 0.6,
        (4.0, 15.55, 6.4, 12.0, 15.7, 7.4))
    add(p, "planter_socket_l", "atrium_floor", "made:PlanterSocket#planter_socket_l", PLANTER, 0.75, 0.05,
        (-4.6, 0.52, 9.2, -3.7, 1.15, 10.1))
    add(p, "planter_socket_r", "atrium_floor", "made:PlanterSocket#planter_socket_r", PLANTER, 0.75, 0.05,
        (3.7, 0.52, 9.2, 4.6, 1.15, 10.1))
    add(p, "bicycle_bay", "foundation_plinth", "made:BicycleBay#bicycle_bay", BIKE, 0.55, 0.3,
        (8.5, 0.02, 8.6, 14.5, 0.1, 11.4))
    add(p, "story_plaque", "atrium_left", "made:StoryPlaque#story_plaque", PLAQUE, 0.4, 0.25,
        (-4.85, 1.3, 9.6, -4.7, 2.3, 10.8))
    add(p, "chroma_roof", "roof_canopy", "made:RoofCanopy#chroma_roof", (0.80, 0.10, 0.14, 1.0), 0.4, 0.16,
        (-8.0, 16.55, -5.5, 8.0, 17.25, 5.5))
    meta = dict(
        title="ANU Hanna Neumann Hackathon Hub",
        blurb="Four-storey glass-and-steel CSIT seminar block with a projecting glazed atrium, vertical fins, and sliding entry leaves.",
        mass=410000.0,
        storeys=4,
        footprint=520.0,
        tint=(0.45, 0.58, 0.66),
        freq=246.0,
        extra_clip="hackathon_demo_lighting",
        latlon=(-35.277, 149.119),
        door_l=(-1.5, 1.7, 7.68),
        door_r=(1.5, 1.7, 7.68),
        louvre=(0.0, 15.6, 6.9),
        shell=(0.0, 8.0, 0.0),
    )
    return p, meta


def build_kambri() -> tuple[list[Part], dict]:
    """Timber canopy hall, tiered amphitheatre, and a creek footbridge to the west."""
    p: list[Part] = []
    add(p, "foundation_plinth", None, "made:FoundationPlinth#foundation_plinth", STONE, 0.84, 0.04,
        (-10.5, 0.0, -8.2, 14.2, 0.28, 8.6))
    add(p, "interior_floor", "foundation_plinth", "made:InteriorFloor#interior_floor", TIMBER, 0.62, 0.05,
        (-8.2, 0.28, -6.2, 12.2, 0.48, 6.4))
    add(p, "wall_back", "foundation_plinth", "made:BuildingEnvelope#wall_back", TIMBER_DARK, 0.6, 0.06,
        (-8.6, 0.28, -6.6, 12.6, 4.6, -5.9))
    add(p, "wall_left", "foundation_plinth", "made:BuildingEnvelope#wall_left", TIMBER, 0.58, 0.05,
        (-8.6, 0.28, -6.6, -7.9, 4.6, 6.6))
    add(p, "wall_right", "foundation_plinth", "made:BuildingEnvelope#wall_right", TIMBER, 0.58, 0.05,
        (11.9, 0.28, -6.6, 12.6, 4.6, 6.6))
    add(p, "wall_front_l", "foundation_plinth", "made:BuildingEnvelope#wall_front_l", TIMBER, 0.58, 0.05,
        (-8.6, 0.28, 5.9, -1.4, 4.6, 6.6))
    add(p, "wall_front_r", "foundation_plinth", "made:BuildingEnvelope#wall_front_r", TIMBER, 0.58, 0.05,
        (1.4, 0.28, 5.9, 12.6, 4.6, 6.6))
    add(p, "wall_front_lintel", "foundation_plinth", "made:BuildingEnvelope#wall_front_lintel", TIMBER_DARK, 0.55, 0.06,
        (-1.4, 2.7, 5.9, 1.4, 4.6, 6.6))
    add(p, "entry_door_leaf_l", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_l", DOOR, 0.5, 0.08,
        (-1.32, 0.35, 6.05, -0.06, 2.6, 6.18))
    add(p, "entry_door_leaf_r", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_r", DOOR, 0.5, 0.08,
        (0.06, 0.35, 6.05, 1.32, 2.6, 6.18))
    posts = [(-7.4, -5.6), (-7.4, 5.4), (2.0, -5.6), (2.0, 5.4), (11.2, -5.6), (11.2, 5.4)]
    for i, (x, z) in enumerate(posts):
        parent = "interior_floor" if i == 0 else "post_0"
        add(p, f"post_{i}", parent, f"made:Column#post_{i}", TIMBER_DARK, 0.55, 0.05,
            (x, 0.45, z, x + 0.42, 5.55, z + 0.42))
    add(p, "roof_canopy", "post_0", "made:RoofCanopy#roof_canopy", TIMBER, 0.5, 0.08,
        (-9.4, 5.45, -7.4, 13.4, 5.9, 8.2))
    add(p, "roof_ridge", "roof_canopy", "made:RoofCanopy#roof_ridge", TIMBER_DARK, 0.48, 0.08,
        (-2.0, 5.85, -4.0, 8.0, 6.7, 5.0))
    add(p, "tier_0", "foundation_plinth", "made:AmphitheatreTier#tier_0", STONE, 0.82, 0.04,
        (-6.4, 0.0, 8.4, 6.4, 0.38, 11.2))
    add(p, "tier_1", "tier_0", "made:AmphitheatreTier#tier_1", STONE, 0.82, 0.04,
        (-5.2, 0.38, 9.5, 5.2, 0.76, 12.0))
    add(p, "tier_2", "tier_1", "made:AmphitheatreTier#tier_2", STONE, 0.82, 0.04,
        (-4.0, 0.76, 10.5, 4.0, 1.14, 12.6))
    add(p, "footbridge_deck", "foundation_plinth", "made:Footbridge#footbridge_deck", TIMBER, 0.55, 0.06,
        (-24.5, 1.15, -1.15, -8.4, 1.38, 1.15))
    add(p, "footbridge_rail_l", "footbridge_deck", "made:Footbridge#footbridge_rail_l", TIMBER_DARK, 0.5, 0.06,
        (-24.4, 1.38, 0.85, -8.5, 2.05, 1.08))
    add(p, "footbridge_rail_r", "footbridge_deck", "made:Footbridge#footbridge_rail_r", TIMBER_DARK, 0.5, 0.06,
        (-24.4, 1.38, -1.08, -8.5, 2.05, -0.85))
    add(p, "pier_0", "footbridge_deck", "made:Column#pier_0", CONCRETE, 0.7, 0.08,
        (-22.2, 0.0, -0.35, -21.5, 1.2, 0.35))
    add(p, "pier_1", "pier_0", "made:Column#pier_1", CONCRETE, 0.7, 0.08,
        (-15.4, 0.0, -0.35, -14.7, 1.2, 0.35))
    add(p, "louvre_blade_0", "roof_canopy", "made:Louvre#louvre_blade_0", TIMBER_DARK, 0.5, 0.08,
        (-6.0, 5.15, 6.8, -2.2, 5.32, 7.8))
    add(p, "louvre_blade_1", "louvre_blade_0", "made:Louvre#louvre_blade_1", TIMBER_DARK, 0.5, 0.08,
        (0.2, 5.15, 6.8, 4.0, 5.32, 7.8))
    add(p, "louvre_blade_2", "louvre_blade_0", "made:Louvre#louvre_blade_2", TIMBER_DARK, 0.5, 0.08,
        (5.4, 5.15, 6.8, 9.2, 5.32, 7.8))
    add(p, "planter_socket_l", "tier_0", "made:PlanterSocket#planter_socket_l", PLANTER, 0.75, 0.04,
        (-7.2, 0.28, 7.0, -6.3, 0.95, 7.9))
    add(p, "planter_socket_r", "tier_0", "made:PlanterSocket#planter_socket_r", PLANTER, 0.75, 0.04,
        (6.6, 0.28, 7.0, 7.5, 0.95, 7.9))
    add(p, "bicycle_bay", "foundation_plinth", "made:BicycleBay#bicycle_bay", BIKE, 0.6, 0.2,
        (8.8, 0.02, 7.2, 13.2, 0.1, 8.4))
    add(p, "story_plaque", "wall_front_l", "made:StoryPlaque#story_plaque", PLAQUE, 0.45, 0.15,
        (-4.6, 1.3, 6.58, -2.4, 2.2, 6.74))
    add(p, "chroma_roof", "foundation_plinth", "made:RoofCanopy#chroma_roof", (0.12, 0.34, 0.76, 1.0), 0.28, 0.12,
        (-7.2, 5.35, -4.6, 9.4, 6.15, 5.2))
    add(p, "chroma_pier", "foundation_plinth", "made:Column#chroma_pier", (0.78, 0.12, 0.14, 1.0), 0.4, 0.1,
        (9.6, 0.28, 2.4, 12.4, 3.4, 5.6))
    add(p, "chroma_forecourt", "foundation_plinth", "made:ForecourtPaving#chroma_forecourt", (0.82, 0.08, 0.12, 1.0), 0.45, 0.06,
        (-5.2, 0.48, 6.5, 5.2, 0.92, 11.2))
    meta = dict(
        title="ANU Kambri Cultural Pavilion",
        blurb="Timber-canopy amphitheatre hall with tiered stone seating and a creek footbridge reaching west. The creek itself is not modelled.",
        mass=96000.0,
        storeys=1,
        footprint=380.0,
        tint=(0.58, 0.40, 0.24),
        freq=164.0,
        extra_clip="canopy_louvre_and_bridge_sway",
        latlon=(-35.277, 149.122),
        door_l=(-1.32, 1.45, 6.12),
        door_r=(1.32, 1.45, 6.12),
        louvre=(1.5, 5.2, 7.3),
        shell=(2.0, 3.0, 0.0),
    )
    return p, meta


def build_reid() -> tuple[list[Part], dict]:
    """Limestone lecture pavilion with a front colonnade and a raised rear hall."""
    p: list[Part] = []
    add(p, "foundation_plinth", None, "made:FoundationPlinth#foundation_plinth", LIMESTONE, 0.78, 0.05,
        (-18.4, 0.0, -11.2, 18.4, 0.48, 13.2))
    add(p, "interior_floor", "foundation_plinth", "made:InteriorFloor#interior_floor", DARK_FLOOR, 0.68, 0.06,
        (-16.2, 0.48, -9.2, 16.2, 0.64, 9.6))
    add(p, "wall_left", "foundation_plinth", "made:BuildingEnvelope#wall_left", LIMESTONE, 0.7, 0.05,
        (-17.2, 0.48, -10.0, -16.3, 11.4, 10.2))
    add(p, "wall_right", "foundation_plinth", "made:BuildingEnvelope#wall_right", LIMESTONE, 0.7, 0.05,
        (16.3, 0.48, -10.0, 17.2, 11.4, 10.2))
    add(p, "wall_back", "foundation_plinth", "made:BuildingEnvelope#wall_back", LIMESTONE, 0.7, 0.05,
        (-17.2, 0.48, -10.0, 17.2, 11.4, -9.1))
    add(p, "wall_front_l", "foundation_plinth", "made:BuildingEnvelope#wall_front_l", LIMESTONE, 0.7, 0.05,
        (-17.2, 0.48, 9.3, -1.55, 11.4, 10.2))
    add(p, "wall_front_r", "foundation_plinth", "made:BuildingEnvelope#wall_front_r", LIMESTONE, 0.7, 0.05,
        (1.55, 0.48, 9.3, 17.2, 11.4, 10.2))
    add(p, "wall_front_lintel", "foundation_plinth", "made:BuildingEnvelope#wall_front_lintel", LIMESTONE, 0.7, 0.05,
        (-1.55, 3.15, 9.3, 1.55, 11.4, 10.2))
    add(p, "entry_door_leaf_l", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_l", DOOR, 0.48, 0.1,
        (-1.45, 0.52, 9.45, -0.06, 3.05, 9.6))
    add(p, "entry_door_leaf_r", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_r", DOOR, 0.48, 0.1,
        (0.06, 0.52, 9.45, 1.45, 3.05, 9.6))
    add(p, "lecture_mass", "wall_back", "made:BuildingEnvelope#lecture_mass", LIMESTONE, 0.68, 0.05,
        (-8.4, 11.35, -9.6, 8.4, 14.4, 1.2))
    add(p, "window_band_0", "wall_front_l", "made:Window#window_band_0", GLASS_DEEP, 0.12, 0.22,
        (-15.4, 4.4, 10.15, -2.4, 6.3, 10.35))
    add(p, "window_band_1", "wall_front_r", "made:Window#window_band_1", GLASS_DEEP, 0.12, 0.22,
        (2.4, 4.4, 10.15, 15.4, 6.3, 10.35))
    add(p, "window_band_2", "wall_front_l", "made:Window#window_band_2", GLASS_DEEP, 0.12, 0.22,
        (-15.4, 7.6, 10.15, -2.4, 9.6, 10.35))
    add(p, "window_band_3", "wall_front_r", "made:Window#window_band_3", GLASS_DEEP, 0.12, 0.22,
        (2.4, 7.6, 10.15, 15.4, 9.6, 10.35))
    xs = (-14.0, -9.2, -4.4, 0.0, 4.4, 9.2, 14.0)
    for i, x in enumerate(xs):
        parent = "foundation_plinth" if i == 0 else "column_0"
        add(p, f"column_{i}", parent, f"made:Column#column_{i}", (0.90, 0.87, 0.80, 1.0), 0.62, 0.06,
            (x - 0.32, 0.48, 11.15, x + 0.32, 4.35, 11.8))
    add(p, "colonnade_beam", "column_0", "made:Column#colonnade_beam", LIMESTONE, 0.65, 0.06,
        (-15.2, 4.25, 11.05, 15.2, 4.7, 11.95))
    add(p, "entry_steps", "foundation_plinth", "made:EntrySteps#entry_steps", STONE, 0.84, 0.04,
        (-3.2, 0.0, 10.15, 3.2, 0.48, 12.8))
    add(p, "roof_canopy", "lecture_mass", "made:RoofCanopy#roof_canopy", CHARCOAL, 0.48, 0.3,
        (-17.6, 11.35, -10.4, 17.6, 11.7, 10.6))
    add(p, "louvre_blade_0", "colonnade_beam", "made:Louvre#louvre_blade_0", STEEL, 0.4, 0.5,
        (-13.0, 4.85, 11.9, -6.0, 5.0, 12.7))
    add(p, "louvre_blade_1", "louvre_blade_0", "made:Louvre#louvre_blade_1", STEEL, 0.4, 0.5,
        (-2.4, 4.85, 11.9, 2.4, 5.0, 12.7))
    add(p, "louvre_blade_2", "louvre_blade_0", "made:Louvre#louvre_blade_2", STEEL, 0.4, 0.5,
        (6.0, 4.85, 11.9, 13.0, 5.0, 12.7))
    add(p, "planter_socket_l", "entry_steps", "made:PlanterSocket#planter_socket_l", PLANTER, 0.75, 0.05,
        (-5.2, 0.48, 10.8, -4.3, 1.15, 11.7))
    add(p, "planter_socket_r", "entry_steps", "made:PlanterSocket#planter_socket_r", PLANTER, 0.75, 0.05,
        (4.3, 0.48, 10.8, 5.2, 1.15, 11.7))
    add(p, "bicycle_bay", "foundation_plinth", "made:BicycleBay#bicycle_bay", BIKE, 0.58, 0.22,
        (10.5, 0.02, 11.2, 16.8, 0.1, 12.8))
    add(p, "story_plaque", "column_3", "made:StoryPlaque#story_plaque", PLAQUE, 0.42, 0.18,
        (1.9, 1.4, 11.75, 3.5, 2.3, 11.92))
    meta = dict(
        title="UNSW Canberra Reid Lecture Pavilion",
        blurb="Constitution Avenue limestone lecture pavilion: ground-floor colonnade, banded windows, and a raised rear lecture mass.",
        mass=360000.0,
        storeys=3,
        footprint=640.0,
        tint=(0.82, 0.78, 0.70),
        freq=210.0,
        extra_clip="lecture_hall_lighting",
        latlon=(-35.282, 149.142),
        door_l=(-1.45, 1.75, 9.52),
        door_r=(1.45, 1.75, 9.52),
        louvre=(0.0, 4.9, 12.2),
        shell=(0.0, 6.0, 0.0),
    )
    return p, meta


def build_adfa() -> tuple[list[Part], dict]:
    """Brick research auditorium, raised roof lantern, and a lower courtyard wing."""
    p: list[Part] = []
    add(p, "foundation_plinth", None, "made:FoundationPlinth#foundation_plinth", CONCRETE, 0.8, 0.06,
        (-14.4, 0.0, -12.2, 22.4, 0.4, 12.4))
    add(p, "interior_floor", "foundation_plinth", "made:InteriorFloor#interior_floor", DARK_FLOOR, 0.7, 0.06,
        (-12.2, 0.4, -10.2, 11.6, 0.56, 7.2))
    add(p, "wall_left", "foundation_plinth", "made:BuildingEnvelope#wall_left", ADFA_BRICK, 0.74, 0.05,
        (-13.0, 0.4, -11.0, -12.15, 9.4, 8.2))
    add(p, "wall_right", "foundation_plinth", "made:BuildingEnvelope#wall_right", ADFA_BRICK, 0.74, 0.05,
        (11.7, 0.4, -11.0, 12.55, 9.4, 8.2))
    add(p, "wall_back", "foundation_plinth", "made:BuildingEnvelope#wall_back", ADFA_BRICK, 0.74, 0.05,
        (-13.0, 0.4, -11.0, 12.55, 9.4, -10.15))
    add(p, "wall_front_l", "foundation_plinth", "made:BuildingEnvelope#wall_front_l", ADFA_BRICK, 0.74, 0.05,
        (-13.0, 0.4, 7.35, -1.5, 9.4, 8.2))
    add(p, "wall_front_r", "foundation_plinth", "made:BuildingEnvelope#wall_front_r", ADFA_BRICK, 0.74, 0.05,
        (1.5, 0.4, 7.35, 12.55, 9.4, 8.2))
    add(p, "wall_front_lintel", "foundation_plinth", "made:BuildingEnvelope#wall_front_lintel", ADFA_BRICK, 0.74, 0.05,
        (-1.5, 3.2, 7.35, 1.5, 9.4, 8.2))
    add(p, "entry_door_leaf_l", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_l", CHARCOAL, 0.42, 0.18,
        (-1.4, 0.45, 7.5, -0.06, 3.1, 7.64))
    add(p, "entry_door_leaf_r", "wall_front_lintel", "made:EntryDoor#entry_door_leaf_r", CHARCOAL, 0.42, 0.18,
        (0.06, 0.45, 7.5, 1.4, 3.1, 7.64))
    add(p, "foyer_glass_l", "wall_front_l", "made:Foyer#foyer_glass_l", GLASS, 0.12, 0.24,
        (-4.8, 0.45, 8.15, -4.5, 4.6, 11.4))
    add(p, "foyer_glass_r", "wall_front_r", "made:Foyer#foyer_glass_r", GLASS, 0.12, 0.24,
        (4.5, 0.45, 8.15, 4.8, 4.6, 11.4))
    add(p, "foyer_roof", "foyer_glass_l", "made:Foyer#foyer_roof", CONCRETE, 0.6, 0.1,
        (-5.0, 4.55, 8.0, 5.0, 4.9, 11.6))
    add(p, "roof_canopy", "wall_front_lintel", "made:RoofCanopy#roof_canopy", CHARCOAL, 0.5, 0.28,
        (-13.4, 9.35, -11.4, 12.9, 9.75, 8.6))
    add(p, "roof_lantern", "roof_canopy", "made:RoofCanopy#roof_lantern", GLASS_DEEP, 0.16, 0.3,
        (-5.5, 9.7, -5.5, 5.5, 13.6, 2.4))
    add(p, "courtyard_wing", "foundation_plinth", "made:CourtyardWing#courtyard_wing", ADFA_BRICK, 0.74, 0.05,
        (14.2, 0.0, -6.5, 21.8, 5.4, 10.2))
    add(p, "courtyard_window", "courtyard_wing", "made:Window#courtyard_window", GLASS, 0.12, 0.22,
        (14.15, 1.4, -2.2, 14.32, 3.6, 4.4))
    add(p, "link_bridge", "courtyard_wing", "made:LinkBridge#link_bridge", CONCRETE, 0.55, 0.12,
        (12.4, 3.15, 1.2, 14.4, 3.55, 4.2))
    add(p, "window_hall_l", "wall_front_l", "made:Window#window_hall_l", GLASS_DEEP, 0.12, 0.2,
        (-10.4, 4.6, 8.15, -2.6, 7.4, 8.35))
    add(p, "window_hall_r", "wall_front_r", "made:Window#window_hall_r", GLASS_DEEP, 0.12, 0.2,
        (2.6, 4.6, 8.15, 10.2, 7.4, 8.35))
    add(p, "louvre_blade_0", "foyer_roof", "made:Louvre#louvre_blade_0", STEEL, 0.38, 0.55,
        (-4.2, 4.95, 9.0, -1.6, 5.1, 11.0))
    add(p, "louvre_blade_1", "louvre_blade_0", "made:Louvre#louvre_blade_1", STEEL, 0.38, 0.55,
        (-1.0, 4.95, 9.0, 1.0, 5.1, 11.0))
    add(p, "louvre_blade_2", "louvre_blade_0", "made:Louvre#louvre_blade_2", STEEL, 0.38, 0.55,
        (1.6, 4.95, 9.0, 4.2, 5.1, 11.0))
    add(p, "planter_socket_l", "foyer_glass_l", "made:PlanterSocket#planter_socket_l", PLANTER, 0.75, 0.05,
        (-6.2, 0.4, 9.0, -5.3, 1.05, 9.9))
    add(p, "planter_socket_r", "foyer_glass_r", "made:PlanterSocket#planter_socket_r", PLANTER, 0.75, 0.05,
        (5.3, 0.4, 9.0, 6.2, 1.05, 9.9))
    add(p, "bicycle_bay", "foundation_plinth", "made:BicycleBay#bicycle_bay", BIKE, 0.58, 0.25,
        (15.2, 0.02, 8.4, 21.0, 0.12, 11.6))
    add(p, "story_plaque", "wall_front_r", "made:StoryPlaque#story_plaque", PLAQUE, 0.45, 0.2,
        (6.4, 1.35, 8.18, 8.6, 2.25, 8.36))
    meta = dict(
        title="UNSW ADFA Innovation Auditorium",
        blurb="Campbell brick research auditorium with a raised glazed roof lantern, a glazed foyer, and a lower courtyard wing linked across an open court.",
        mass=275000.0,
        storeys=2,
        footprint=560.0,
        tint=(0.52, 0.30, 0.24),
        freq=148.0,
        extra_clip="auditorium_house_lights",
        latlon=(-35.291, 149.166),
        door_l=(-1.4, 1.75, 7.57),
        door_r=(1.4, 1.75, 7.57),
        louvre=(0.0, 5.0, 10.0),
        shell=(0.0, 4.8, -1.0),
    )
    return p, meta


BUILDERS = {
    "canberra-early-morning-centre": build_emc,
    "anu-hanna-neumann-hackathon-hub": build_hanna,
    "anu-kambri-cultural-pavilion": build_kambri,
    "unsw-canberra-reid-campus": build_reid,
    "unsw-adfa-innovation-auditorium": build_adfa,
}


def fnum(value: float) -> str:
    return f"{value:.4f}"


def ring(x0: float, y: float, z0: float, x1: float, z1: float, inset: float) -> list[list[float]]:
    """16-point superellipse. Narrow members stay elliptical; wide slabs stay chamfered."""
    xa, xb = x0 + inset, x1 - inset
    za, zb = z0 + inset, z1 - inset
    if xb - xa < 1e-3 or zb - za < 1e-3:
        xa, xb, za, zb = x0, x1, z0, z1
    cx = (xa + xb) * 0.5
    cz = (za + zb) * 0.5
    rx = max((xb - xa) * 0.5, 1e-4)
    rz = max((zb - za) * 0.5, 1e-4)
    exponent = 2.35 if min(rx, rz) * 2.0 < 0.8 else 3.5
    pts = []
    for i in range(16):
        ang = 2.0 * math.pi * i / 16.0
        c = math.cos(ang)
        s = math.sin(ang)
        ex = math.copysign(abs(c) ** (2.0 / exponent), c)
        ez = math.copysign(abs(s) ** (2.0 / exponent), s)
        pts.append([cx + rx * ex, y, cz + rz * ez])
    return pts


def fmt_section(points: list[list[float]]) -> str:
    return "[" + ",".join("[" + ",".join(fnum(v) for v in pt) + "]" for pt in points) + "]"


def loft_line(var: str, box: tuple[float, float, float, float, float, float]) -> str:
    x0, y0, z0, x1, y1, z1 = box
    dy = y1 - y0
    plan = min(x1 - x0, z1 - z0)
    collar = plan < 1.8 and dy > max(0.4, plan * 1.3)
    if collar:
        cx = (x0 + x1) * 0.5
        cz = (z0 + z1) * 0.5
        hx = (x1 - x0) * 0.5 * 1.18
        hz = (z1 - z0) * 0.5 * 1.18
        stations = [
            (cx - hx, y0, cz - hz, cx + hx, cz + hz),
            (x0, y0 + dy * 0.18, z0, x1, z1),
            (x0, y1 - dy * 0.18, z0, x1, z1),
            (cx - hx, y1, cz - hz, cx + hx, cz + hz),
        ]
        sections = ",".join(fmt_section(ring(a, y, c, b, d, 0.0)) for a, y, c, b, d in stations)
    else:
        inset = min(plan * 0.02, 0.2)
        ys = [y0, y0 + dy * 0.18, y1 - dy * 0.18, y1]
        insets = [inset, 0.0, 0.0, inset]
        sections = ",".join(fmt_section(ring(x0, y, z0, x1, z1, ins)) for y, ins in zip(ys, insets))
    return (
        f"let {var} = capability.invoke(\"hypermedia.manifold.loft\", "
        f"{{sections:[{sections}],interpolation:\"cubic\",samples:2,caps:true}});"
    )


def color_lit(color: tuple[float, float, float, float]) -> str:
    return "[" + ", ".join(fnum(c) for c in color) + "]"


def vibe_source(slug: str, parts: list[Part], meta: dict) -> str:
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    lines = [
        f"// {meta['title']} ({slug}) — TW-05 authored manufactured building.",
        "// +Y up, +Z street-forward, plinth contact y=0.0 m. DOM-AX-1: no organism mesh and no natural terrain.",
        "// Empty AREF sockets only: poiesis:hasPlantingSocket poiesis:hasStockingSocket",
        "// Walk-in foyer is a recessed opening between front wall leaves, with separate hinged door meshes.",
        "requires [capability(\"capability.invoke\")];",
    ]
    for part in parts:
        lines.append(loft_line(f"m_{part.key}", part.box))
    part_lits = []
    for part in parts:
        parent = "" if part.parent is None else f"parent:\"{part.parent}\","
        part_lits.append(
            "{key:\"%s\",%smesh:m_%s,semantic_id:\"%s\",color:%s,roughness:%.2f,metallic:%.2f,shading:\"smooth\"}"
            % (part.key, parent, part.key, part.semantic, color_lit(part.color), part.rough, part.metal)
        )
    lines.append(
        "let assembly = capability.invoke(\"hypermedia.manifold.sweep_assembly_profile\", "
        "{title:\"%s\",parts:[%s]});" % (meta["title"], ",".join(part_lits))
    )
    tint = meta["tint"]
    lat, lon = meta["latlon"]
    mass = meta["mass"]
    dx, dy, dz = meta["door_l"]
    rx, ry, rz = meta["door_r"]
    lx, ly, lz = meta["louvre"]
    sx, sy, sz = meta["shell"]
    lines.append(
        f"""let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: assembly.mesh, mode: "decimate", target_triangles: 6400, max_error: 0.08}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{mesh: frame_mesh, iterations: 4}});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{mesh: frame_mesh, uvs: unwrapped.uvs}});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{side: 512, seed: {abs(hash(slug)) % 100000}, tint: [{tint[0]:.3f},{tint[1]:.3f},{tint[2]:.3f}], contrast: 0.28, relief: 0.004, bands: [10, 3], band_strength: 0.32, roughness: 0.55, metallic: 0.08}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{closure: "principled_v2", base_color: [{tint[0]:.3f},{tint[1]:.3f},{tint[2]:.3f}], roughness: 0.48, metallic: 0.08, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json, colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm, albedo: surface_maps.colour, entity_iri: "{entity}", topology: true, spatial_index: true}});
let cdag = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {{source_10d: pbr_base, bake_octahedral_impostor: false}});
let impo_bake = capability.invoke("hypermedia.manifold.bake_raytraced_emf_impostor_10d", {{source_10d: pbr_base, impostor_grid: 4, impostor_view_resolution: 32, aa_samples: 1}});
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{source: pbr_base, joints: [
{{iri: "{entity}#joint_structural_datum", swing_twist_rad: [0.04, 0.04, -0.04, 0.04], solver_regime: 0, bone_length_m: 1.2, segment_mass_kg: {mass * 0.72:.1f}, epistemic_tier: 1, confidence_q8: 230}},
{{iri: "{entity}#joint_structural_shell", parent: 0, swing_twist_rad: [0.05, 0.05, -0.05, 0.05], solver_regime: 0, bone_length_m: 4.0, segment_mass_kg: {mass * 0.22:.1f}, epistemic_tier: 1, confidence_q8: 230}},
{{iri: "{entity}#joint_entry_door_l", parent: 1, swing_twist_rad: [0.12, 0.12, -1.45, 0.05], solver_regime: 1, bone_length_m: 1.1, segment_mass_kg: 48.0, epistemic_tier: 1, confidence_q8: 230}},
{{iri: "{entity}#joint_entry_door_r", parent: 1, swing_twist_rad: [0.12, 0.12, -0.05, 1.45], solver_regime: 1, bone_length_m: 1.1, segment_mass_kg: 48.0, epistemic_tier: 1, confidence_q8: 230}},
{{iri: "{entity}#joint_louvre", parent: 1, swing_twist_rad: [0.55, 0.55, -0.15, 0.15], solver_regime: 1, bone_length_m: 0.8, segment_mass_kg: 36.0, epistemic_tier: 1, confidence_q8: 220}},
{{iri: "{entity}#joint_story_plaque", parent: 0, swing_twist_rad: [0.08, 0.08, -0.08, 0.08], solver_regime: 0, bone_length_m: 0.4, segment_mass_kg: 12.0, epistemic_tier: 1, confidence_q8: 220}}
]}});
let rig_binds = [
{{iri: "{entity}#joint_structural_datum", world_position_m: [0.0, 0.0, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0]}},
{{iri: "{entity}#joint_structural_shell", world_position_m: [{sx:.3f}, {sy:.3f}, {sz:.3f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0]}},
{{iri: "{entity}#joint_entry_door_l", world_position_m: [{dx:.3f}, {dy:.3f}, {dz:.3f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0]}},
{{iri: "{entity}#joint_entry_door_r", world_position_m: [{rx:.3f}, {ry:.3f}, {rz:.3f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0]}},
{{iri: "{entity}#joint_louvre", world_position_m: [{lx:.3f}, {ly:.3f}, {lz:.3f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0]}},
{{iri: "{entity}#joint_story_plaque", world_position_m: [1.5, 1.6, 1.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0]}}
];
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope", falloff_m: 8.0, actor_group_iri: "{entity}#joint_structural_datum", context_iri: "{entity}"}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope", falloff_m: 8.0, actor_group_iri: "{entity}#joint_structural_datum", context_iri: "{entity}", morph_targets: [{{iri: "{entity}#morph_NightWindowWarmGlow", deltas: [{{vertex: 0, position_m: [0.0, 0.0, 0.01]}}, {{vertex: 1, position_m: [0.0, 0.004, 0.0]}}]}}, {{iri: "{entity}#morph_louvre_track", deltas: [{{vertex: 2, position_m: [0.0, 0.02, 0.0]}}]}}]}});
let pheno_day = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: {mass * 0.98:.1f}, rest_height_m: 6.0, pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.004, initial_spring_velocity_m_s: 0.0}});
let pheno_dusk = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: {mass * 1.02:.1f}, rest_height_m: 6.0, pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.004, initial_spring_velocity_m_s: 0.0}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{source: skl2.container_10d, taxon_iri: "{entity}", envelope: {{length_m: [8.0, 48.0], width_m: [8.0, 48.0], height_m: [3.0, 24.0], mass_kg: [{mass * 0.4:.1f}, {mass * 1.8:.1f}]}}, frame_mass_kg: {mass:.1f}, phenotypes: [{{mesh: base_skin.mesh, mass_kg: {mass:.1f}}}, {{mesh: pheno_day.mesh, mass_kg: {mass * 0.98:.1f}}}, {{mesh: pheno_dusk.mesh, mass_kg: {mass * 1.02:.1f}}}], mode_count: 2, affordances: [
{{action_iri: "{entity}#trigger_portal_enter_foyer", anchor_joint_iri: "{entity}#joint_entry_door_l", capability_iri: "https://qualia.poiesis.org/ontology#PortalEnterFoyer", topic_iri: "https://qualia.poiesis.org/topic/trigger_portal_enter_foyer", category: "physical"}},
{{action_iri: "{entity}#trigger_hackathon_demo_mode", anchor_joint_iri: "{entity}#joint_structural_shell", capability_iri: "https://qualia.poiesis.org/ontology#HackathonDemoMode", topic_iri: "https://qualia.poiesis.org/topic/trigger_hackathon_demo_mode", category: "sensing"}},
{{action_iri: "{entity}#trigger_story_capsule_anchor", anchor_joint_iri: "{entity}#joint_story_plaque", capability_iri: "https://qualia.poiesis.org/ontology#StoryCapsuleAnchor", topic_iri: "https://qualia.poiesis.org/topic/trigger_story_capsule_anchor", category: "sensing"}},
{{action_iri: "{entity}#trigger_dusk_architectural_lighting", anchor_joint_iri: "{entity}#joint_structural_datum", capability_iri: "https://qualia.poiesis.org/ontology#DuskArchitecturalLighting", topic_iri: "https://qualia.poiesis.org/topic/trigger_dusk_architectural_lighting", category: "sensing"}},
{{action_iri: "{entity}#trigger_steward_charter_inspect", anchor_joint_iri: "{entity}#joint_story_plaque", capability_iri: "https://qualia.poiesis.org/ontology#StewardCharterInspect", topic_iri: "https://qualia.poiesis.org/topic/trigger_steward_charter_inspect", category: "sensing"}}
], developmental_keyframes: [{{age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0}}, {{age_days: 1825.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 0.99}}, {{age_days: 4745.0, stage: 3, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 0.97}}]}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{source: base_skin.mesh, geometry_iri: "{entity}#gtop", metric_regime: "Euclidean", graphs: [{{graph_iri: "{entity}#socket_entry_threshold_socket_story_plaque_socket_bicycle_or_vehicle_bay_planting", role: "SemanticOverlay", morphology: "DirectedMultigraph", anchors: [{{domain: "Vertex", cell_index: 0}}, {{domain: "Vertex", cell_index: 1}}, {{domain: "Vertex", cell_index: 2}}, {{domain: "Vertex", cell_index: 3}}, {{domain: "Vertex", cell_index: 4}}], edges: []}}]}});
let clip_doors = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[0.0,1.20,0.0]}}], fps:24, duration:1.6, easing:"ease_in_out", property:"rotation"}});
let clip_louvre = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.35,0.0,0.0]}},{{time:1.0,value:[-0.15,0.0,0.0]}}], fps:24, duration:2.4, easing:"smoothstep", property:"rotation"}});
let clip_extra = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[0.0,0.08,0.0]}}], fps:24, duration:1.8, easing:"smoothstep", property:"position"}});
let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {{strips: [{{name:"entry_portal_doors_open_close", start_time:0.0, end_time:1.6, weight:1.0, blend_mode:"replace", start_val:[0.0,0.0,0.0], end_val:[0.0,1.20,0.0], transition:"cubic"}}, {{name:"ventilation_or_sun_louvre_track", start_time:0.0, end_time:2.4, weight:0.8, blend_mode:"add", start_val:[0.35,0.0,0.0], end_val:[-0.15,0.0,0.0], transition:"sine"}}, {{name:"{meta['extra_clip']}", start_time:0.0, end_time:1.8, weight:1.0, blend_mode:"add", start_val:[0.0,0.0,0.0], end_val:[0.0,0.08,0.0], transition:"smoothstep"}}], eval_time: 0.7}});
let ik_door = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {{root: [{dx:.3f}, 0.5, {dz:.3f}], target: [{dx - 0.7:.3f}, 1.2, {dz + 0.8:.3f}], pole: [0.0, 1.0, 0.0], upper_length: 0.9, lower_length: 0.8}});
let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{bodies: [{{id: "plinth", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 1.2, inv_mass: 0.0}}, {{id: "door_l", position: [{dx:.3f}, {dy:.3f}, {dz:.3f}], velocity: [0.0, 0.0, 0.02], radius: 0.4, inv_mass: 0.02}}], area_override: {{bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 30.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.25, wind: [0.4, 0.0, 0.1]}}, dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0}});
let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {{prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0], curr_position: [0.0, 0.0, 0.0], curr_rotation: [0.0, 0.1305, 0.0, 0.9914], alpha: 0.5, teleport: false}});
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: frame_mesh, mode: "decimate", target_triangles: 2200, max_error: 0.18}});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: frame_mesh, mode: "decimate", target_triangles: 720, max_error: 0.42}});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod1", topology: true, spatial_index: true}});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod2", topology: true, spatial_index: true}});
let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{origin_lat_lon: [{lat:.3f}, {lon:.3f}], base_elevation_m: 570.0, grid_side: 16, record_mode: "strata", strokes: [{{op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian"}}]}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{origin: [-8.0, 0.0, -8.0], voxel_size: 2.0, grid_dims: [4, 4, 4], epoch_s: 1732060800.0, sources: [{{position: [0.0, 2.2, 2.0], e_amplitude: [7.0, 6.0, 5.0], wavelength_nm: 585.0, phase: 0.0, stokes: [0.1, 0.02, 0.0]}}], dipoles: [{{position: [0.0, 1.5, 0.0], dipole_moment: [0.02, 0.04, 0.01], carrier_hz: 50000000.0, potential_v: 230.0, label: "foyer_lighting_bus"}}], constitutive: {{epsilon_r: 5.2, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "civic_building_envelope", label: "{slug} field"}}}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{emf: field_emf, axis: "y", slice_index: 1, width: 256, height: 256, exposure: 1.1}});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{image: spectral_slice}});
let tone_a = capability.invoke("hypermedia.acoustics.synthesize_tone", {{frequency: {meta['freq']:.1f}, sample_rate: 48000, frames: 12000, amplitude: 0.28}});
let tone_af = capability.invoke("hypermedia.acoustics.filter_biquad", {{audio: tone_a, mode: "lowpass", cutoff_hz: {meta['freq'] * 3:.1f}, q: 0.7, gain_db: 0.0}});
let tone_b = capability.invoke("hypermedia.acoustics.synthesize_tone", {{frequency: {meta['freq'] * 2:.1f}, sample_rate: 48000, frames: 12000, amplitude: 0.12}});
let tone_bf = capability.invoke("hypermedia.acoustics.filter_biquad", {{audio: tone_b, mode: "bandpass", cutoff_hz: {meta['freq'] * 2:.1f}, q: 1.4, gain_db: -1.0}});
let cue_mix = capability.invoke("hypermedia.acoustics.mix_tracks", {{tracks: [{{audio: tone_af, gain: 0.75, offset_seconds: 0.0, fade_in_seconds: 0.05, fade_out_seconds: 0.12}}, {{audio: tone_bf, gain: 0.4, offset_seconds: 0.04, fade_in_seconds: 0.06, fade_out_seconds: 0.1}}], master_gain: 0.7}});
let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{audio: cue_mix, bitrate: 96000, format: "qac", species_id: "urn:qualia:artefact:{slug.replace('-', '_')}", cue_profile: "foyer_ambience_v1"}});
let enterable = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {{footprint_area_m2: {meta['footprint']:.1f}, storeys: {int(meta['storeys'])}, window_wall_ratio: 0.42}});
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
"""
    )
    return repair_pass4_vibe("\n".join(lines) + "\n")


def actuation_source(slug: str, meta: dict) -> str:
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    extra = meta["extra_clip"]
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} building actuation. Clips: entry_portal_doors_open_close, ventilation_or_sun_louvre_track, {extra}.
// Triggers: trigger_portal_enter_foyer, trigger_hackathon_demo_mode, trigger_story_capsule_anchor, trigger_dusk_architectural_lighting, trigger_steward_charter_inspect.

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
        mechanism_state: "entry_closed",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(time_s: f64, wind_ms: f64, sun_elev: f64) {{
    let two_pi = 6.283185307179586;
    let louvre = 0.5 + 0.5 * math.sin(two_pi * 0.05 * time_s);
    let dusk = if sun_elev < 0.15 {{ 1.0 }} else {{ 0.0 }};
    return {{
        clip_entry_portal_doors_open_close: 0.0,
        clip_ventilation_or_sun_louvre_track: louvre,
        clip_{extra}: dusk,
        morph_NightWindowWarmGlow: dusk,
        wind_ms: clamp(wind_ms, 0.0, 20.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let proximity = if distance_m < 12.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        trigger_portal_enter_foyer: proximity,
        trigger_story_capsule_anchor: if distance_m < 3.0 {{ 1.0 }} else {{ 0.0 }},
        trigger_hackathon_demo_mode: if trigger_id > 1.5 {{ 1.0 }} else {{ 0.0 }},
        trigger_dusk_architectural_lighting: 0.0,
        trigger_steward_charter_inspect: if distance_m < 2.0 {{ 1.0 }} else {{ 0.0 }},
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, epoch_01: f64) {{
    return {{
        macro_id: macro_id,
        epoch_01: clamp(epoch_01, 0.0, 1.0),
        historical_epoch_blend: clamp(epoch_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "prop_structure",
        load_01: clamp(load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} foyer addressable; SKL2 doors, EONT triggers, and GTOP sockets are live"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(1.2, 2.0, 0.4);
let sample_trigger = on_trigger(1.0, 6.0);
let sample_macro = on_macro(1.0, 0.6);
let sample_summary = summarize_observation(0.4, 3.0);
"""


def ontology_files(slug: str, meta: dict, parts: list[Part]) -> dict[str, str]:
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    mn, mx = aabb_of(parts)
    length = mx[2] - mn[2]
    width = mx[0] - mn[0]
    height = mx[1] - mn[1]
    index = f"""@prefix qualia: <https://qualiadb.org/ontology/> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a poiesis:EngineeredArtefactTwin ;
    dct:title "{meta['title']}" ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    qualia:stratumL0 "plinth_ground_contact_and_engineered_strata_m64" ;
    qualia:stratumL1 "skl2_door_louvre_and_shell_joint_tree" ;
    qualia:stratumL2 "night_window_warm_glow_mrp1" ;
    qualia:stratumL6QuantumPhysics "principled_bsdf_photonic_pbr_and_building_emf_coupling" .
"""
    artefact = f"""@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix made: <urn:qualia:made:> .
@prefix design: <urn:qualia:design:{slug}:> .
@prefix charter: <https://qualia.poiesis.org/charter/> .

design:rev1 a made:Artefact , made:CivicBuilding ;
    dct:title "{meta['title']}" ;
    made:lengthM "{length:.2f}"^^xsd:decimal ;
    made:widthM "{width:.2f}"^^xsd:decimal ;
    made:heightM "{height:.2f}"^^xsd:decimal ;
    made:curbMassKg "{meta['mass']:.1f}"^^xsd:decimal ;
    made:hasComponent <{entity}#foundation_plinth> , <{entity}#entry_door_leaf_l> , <{entity}#entry_door_leaf_r> , <{entity}#roof_canopy> ;
    made:hasPort <{entity}#socket_entry_threshold> , <{entity}#socket_story_plaque> , <{entity}#socket_bicycle_or_vehicle_bay> .

<{entity}> poiesis:hasPlantingSocket <{entity}#socket_planting_aref> ;
    poiesis:hasStockingSocket <{entity}#socket_stocking_aref> ;
    charter:hasProfile <{entity}#profile-natural-person> , <{entity}#profile-community-steward> , <{entity}#profile-public-institution> , <{entity}#profile-permissive-commons> .

<{entity}#socket_entry_threshold> a poiesis:PortalSocket .
<{entity}#socket_story_plaque> a poiesis:StoryCapsuleSocket .
<{entity}#socket_bicycle_or_vehicle_bay> a poiesis:VehicleBaySocket .
<{entity}#socket_planting_aref> a poiesis:PlantingSocket .
<{entity}#socket_stocking_aref> a poiesis:StockingSocket .
<{entity}#profile-permissive-commons> a charter:CustodianshipProfile ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix made: <urn:qualia:made:> .
@prefix design: <urn:qualia:design:{slug}:> .

design:ArtefactShape a sh:NodeShape ;
    sh:targetNode design:rev1 ;
    sh:property [ sh:path made:lengthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:widthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:heightM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:curbMassKg ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path made:hasComponent ; sh:minCount 3 ] ;
    sh:property [ sh:path made:hasPort ; sh:minCount 1 ] .
"""
    return {
        "ontology/index.n3": index,
        "ontology/artefact.n3": artefact,
        "ontology/shapes.shacl.ttl": shapes,
        "ontology/custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "made_world", meta["title"]),
    }


def write_sidecars(slug: str, parts: list[Part], meta: dict) -> None:
    dest = POIESIS / slug
    dest.mkdir(parents=True, exist_ok=True)
    mn, mx = aabb_of(parts)
    if abs(mn[1]) > 1e-6:
        raise SystemExit(f"{slug} plinth is not on y=0 ({mn[1]})")
    plenum = scaffold.render_plenum_manifest(slug, "made_world", "prop_structure", meta["title"], mass_kg=meta["mass"], joint_count=6)
    plenum["spatial_topology"]["aabb_min_m"] = [round(mn[0], 3), 0.0, round(mn[2], 3)]
    plenum["spatial_topology"]["aabb_max_m"] = [round(mx[0], 3), round(mx[1], 3), round(mx[2], 3)]
    span = max(mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2])
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 3)
    plenum["kinematics_animation"]["rig"] = {"section": "SKL2", "joint_count": 6, "root_joint_index": 0}
    plenum["kinematics_animation"]["not_applicable_reason"] = None
    plenum["kinematics_animation"]["state_graph"] = {
        "default_clip": "entry_portal_doors_open_close",
        "clips": {
            "entry_portal_doors_open_close": {"duration_s": 1.6, "looping": False, "stride_m": 0.0},
            "ventilation_or_sun_louvre_track": {"duration_s": 2.4, "looping": True, "stride_m": 0.0},
            meta["extra_clip"]: {"duration_s": 1.8, "looping": False, "stride_m": 0.0},
        },
    }
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": "trigger_portal_enter_foyer", "shape": "box", "radius_m": 4.0, "kind": "portal_transition"},
        {"id": "trigger_story_capsule_anchor", "shape": "sphere", "radius_m": 2.5, "kind": "inspect"},
        {"id": "trigger_dusk_architectural_lighting", "shape": "sphere", "radius_m": 30.0, "kind": "time_of_day"},
        {"id": "trigger_hackathon_demo_mode", "shape": "sphere", "radius_m": 18.0, "kind": "program_mode"},
        {"id": "trigger_steward_charter_inspect", "shape": "sphere", "radius_m": 2.0, "kind": "charter_inspect"},
    ]
    manifest = scaffold.render_manifest_yaml(slug, "made_world", meta["title"])
    manifest = manifest.replace('fiction: false', "fiction: true", 1)
    files = {
        ".gitignore": "target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n*.pyc\n",
        "README.md": (
            f"# {meta['title']}\n\n"
            f"{meta['blurb']} One manufactured building, one directory. "
            "The foyer is a walk-in opening between separate front-wall leaves, with hinged door meshes on their own SKL2 joints. "
            "Planters and stocking points are empty AREF sockets (`poiesis:hasPlantingSocket`, `poiesis:hasStockingSocket`). "
            "No organism and no natural terrain is baked into this model.\n\n"
            "Authored CAD loft, not a survey capture. License: CC-BY-NC-ND-4.0. "
            "Moral rights stay with the author under UDHR Article 27(2) and ICESCR Article 15(1)(c). "
            "Custodianship is a Permissive Commons practice. REQ-CIVICS-001 keeps government civic buildings distinct from people-led civics. "
            "Human review status is unreviewed and advisory.\n"
        ),
        "manifest.q42.yaml": manifest if manifest.endswith("\n") else manifest + "\n",
        "plenum-manifest.json": json.dumps(plenum, indent=2) + "\n",
        "synth.project.json": json.dumps({
            "schema": "synth.project/v2",
            "name": slug,
            "domain": "made_world",
            "fiction": True,
            "entity_iri": f"https://qualia.poiesis.org/entities/{slug}",
            "entry_source": f"source/{slug}.vibe",
            "actuation_source": "source/actuation.vibe",
            "manifest": "manifest.q42.yaml",
            "license": "CC-BY-NC-ND-4.0",
            "quality_profile": "production16",
        }, indent=2) + "\n",
        "dossier/claims.json": json.dumps(scaffold.render_claims(slug, "TW-05"), indent=2) + "\n",
        f"source/{slug}.vibe": vibe_source(slug, parts, meta),
        "source/actuation.vibe": actuation_source(slug, meta),
    }
    files.update(ontology_files(slug, meta, parts))
    for rel, text in files.items():
        path = dest / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
    print(f"emitted {slug} parts={len(parts)} aabb={mn}->{mx}")


def run_synth(args: list[str], log_path: Path) -> None:
    log_path.parent.mkdir(parents=True, exist_ok=True)
    proc = subprocess.run([str(SYNTH), *args], capture_output=True, text=True)
    log_path.write_text((proc.stdout or "") + "\n" + (proc.stderr or ""), encoding="utf-8")
    if proc.returncode != 0:
        tail = (proc.stderr or proc.stdout or "")[-4000:]
        raise SystemExit(f"synth {' '.join(args[:3])} failed ({proc.returncode})\n{tail}")


def produce_slug(slug: str) -> None:
    dest = POIESIS / slug
    stamp = f"tw05-{slug}-{time.strftime('%Y%m%d%H%M%S')}"
    run = RUNS / stamp
    run.mkdir(parents=True)
    hmc = run / f"{slug}.hmc"
    export = run / "export"
    source = dest / "source" / f"{slug}.vibe"
    actuation = dest / "source" / "actuation.vibe"
    run_synth(
        [
            "produce", "--quality-profile", "production16",
            "--source", str(source),
            "--input", "actuation.vibe", "vibe", str(actuation),
            "--out", str(hmc), "--export-dir", str(export),
        ],
        run / "produce.log",
    )
    dist = dest / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    shutil.copytree(export, dist)
    shutil.copy2(hmc, dist / f"{slug}.hmc")
    for kind, src_name, out_name in (
        ("n3", "index.n3", "index.q42"),
        ("n3", "artefact.n3", "artefact.q42"),
    ):
        out = run / out_name
        run_synth(
            ["compile", "--source", str(dest / "ontology" / src_name), "--out", str(out), "--format", kind],
            run / f"compile-{out_name}.log",
        )
        shutil.copy2(out, dist / out_name)
    preview = run / "preview"
    assembly = dist / f"{slug}.10d"
    run_synth(["preview", "--asset", str(assembly), "--out", str(preview)], run / "preview.log")
    prev_dest = dest / "previews"
    prev_dest.mkdir(parents=True, exist_ok=True)
    for item in preview.iterdir():
        if item.is_file() and item.suffix.lower() != ".html":
            shutil.copy2(item, prev_dest / item.name)
    for name in ("turnaround.png", "blueprint.svg"):
        src = dist / name
        if src.is_file() and not (prev_dest / name).is_file():
            shutil.copy2(src, prev_dest / name)
    print(f"sealed {slug} hmc={ (dist / (slug + '.hmc')).stat().st_size }")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Emit and optionally seal TW-05 campus buildings")
    parser.add_argument("--slug", action="append", dest="slugs")
    parser.add_argument("--produce", action="store_true")
    args = parser.parse_args(argv)
    slugs = args.slugs or list(BUILDERS)
    for slug in slugs:
        parts, meta = BUILDERS[slug]()
        write_sidecars(slug, parts, meta)
        if args.produce:
            produce_slug(slug)
    return 0


if __name__ == "__main__":
    sys.exit(main())
